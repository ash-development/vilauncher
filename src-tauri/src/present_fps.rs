//! A game's frame rate, measured from outside: Windows' own event tracing (ETW) reports every
//! `Present` a process makes through DXGI (Direct3D 11 and 12), the same events PresentMon
//! counts. Used for a program the player started themselves, whose console output the
//! launcher never sees (`launcher.rs`, `attach`). Nothing is injected into the program.
//!
//! Starting a real-time trace needs administrator rights, or membership of the "Performance
//! Log Users" group; without them [`PresentWatch::start`] says so and the session keeps its
//! length and memory only. A game that presents through Vulkan or OpenGL only (not DXGI) shows
//! no frames. Other systems have no such events: the watch never starts there.

#[cfg(windows)]
use std::collections::HashSet;
#[cfg(windows)]
use std::sync::atomic::AtomicU64;
#[cfg(windows)]
use std::sync::Mutex;

/// What the trace's callback and the launcher share.
#[cfg(windows)]
#[derive(Default)]
struct Shared {
    /// The processes whose presents count: the game and what it started.
    pids: Mutex<HashSet<u32>>,
    /// How many presents were counted since the launcher last took the count.
    frames: AtomicU64,
}

/// The frames per second over `seconds`, from the number of presents counted in it. `None` when
/// nothing was presented (a loading screen, a minimised window): that is no reading, not 0 fps.
pub(crate) fn fps_over(frames: u64, seconds: f64) -> Option<f64> {
    (frames > 0 && seconds > 0.0).then_some(frames as f64 / seconds)
}

#[cfg(windows)]
pub(crate) use imp::PresentWatch;

#[cfg(not(windows))]
pub(crate) struct PresentWatch;

#[cfg(not(windows))]
impl PresentWatch {
    pub(crate) fn start() -> Result<Self, String> {
        Err("Frame rate from a running program is read on Windows only.".to_owned())
    }

    pub(crate) fn set_pids(&self, _pids: &[u32]) {}

    pub(crate) fn take_frames(&self) -> u64 {
        0
    }

    pub(crate) fn stop(self) {}
}

#[cfg(windows)]
mod imp {
    use super::Shared;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_SUCCESS,
    };
    use windows_sys::Win32::System::Diagnostics::Etw::{
        CloseTrace, ControlTraceW, EnableTraceEx2, OpenTraceW, ProcessTrace, StartTraceW,
        CONTROLTRACE_HANDLE, EVENT_CONTROL_CODE_ENABLE_PROVIDER, EVENT_RECORD,
        EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES,
        EVENT_TRACE_REAL_TIME_MODE, PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME,
        TRACE_LEVEL_INFORMATION, WNODE_FLAG_TRACED_GUID,
    };

    /// Microsoft-Windows-DXGI: its `Present_Start` event (id 42) opens every swap chain present.
    const DXGI: GUID = GUID {
        data1: 0xCA11C036,
        data2: 0x0102,
        data3: 0x4A2D,
        data4: [0xA6, 0xAD, 0xF0, 0x3C, 0xFE, 0xD5, 0xD3, 0xC9],
    };
    const PRESENT_START: u16 = 42;
    /// Counts the sessions this process started, so each has its own name.
    static SESSIONS: AtomicU64 = AtomicU64::new(0);

    /// The trace's property block and the session's name behind it.
    struct Properties {
        buffer: Vec<u64>,
    }

    impl Properties {
        fn new(name: &[u16]) -> Self {
            let head = std::mem::size_of::<EVENT_TRACE_PROPERTIES>();
            let bytes = head + name.len() * 2;
            let mut buffer = vec![0u64; bytes.div_ceil(8)];
            let props = buffer.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
            // SAFETY: the buffer is zeroed, aligned to 8 and big enough for the block and the name.
            unsafe {
                (*props).Wnode.BufferSize = bytes as u32;
                (*props).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
                // 1: event times are the performance counter's ticks, fine enough for frames.
                (*props).Wnode.ClientContext = 1;
                (*props).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
                (*props).Anonymous.FlushThreshold = 0;
                (*props).LoggerNameOffset = head as u32;
            }
            Self { buffer }
        }

        fn ptr(&mut self) -> *mut EVENT_TRACE_PROPERTIES {
            self.buffer.as_mut_ptr().cast()
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// Ends the session called `name`, if there is one.
    fn stop_session(name: &[u16]) {
        let mut props = Properties::new(name);
        // SAFETY: the name is NUL-terminated and the block is sized for it.
        unsafe {
            ControlTraceW(
                CONTROLTRACE_HANDLE { Value: 0 },
                name.as_ptr(),
                props.ptr(),
                EVENT_TRACE_CONTROL_STOP,
            );
        }
    }

    unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
        // SAFETY: ETW passes a live record; `UserContext` is the `Shared` given to OpenTrace,
        // kept alive until the trace thread has ended.
        let (header, shared) = unsafe {
            let record = &*record;
            (&record.EventHeader, &*record.UserContext.cast::<Shared>())
        };
        if header.EventDescriptor.Id != PRESENT_START {
            return;
        }
        if !shared.pids.lock().unwrap().contains(&header.ProcessId) {
            return;
        }
        shared.frames.fetch_add(1, Ordering::Relaxed);
    }

    /// A running trace of the DXGI present events.
    pub(crate) struct PresentWatch {
        shared: Arc<Shared>,
        session: Vec<u16>,
        reader: Option<std::thread::JoinHandle<()>>,
    }

    impl PresentWatch {
        /// Starts the trace. Fails with what to do when Windows refuses it.
        pub(crate) fn start() -> Result<Self, String> {
            let name = wide(&format!(
                "VILauncherFrames-{}-{}",
                std::process::id(),
                SESSIONS.fetch_add(1, Ordering::Relaxed)
            ));
            let mut handle = CONTROLTRACE_HANDLE { Value: 0 };
            let mut props = Properties::new(&name);
            // SAFETY: the name is NUL-terminated and the block is sized for it.
            let mut started = unsafe { StartTraceW(&mut handle, name.as_ptr(), props.ptr()) };
            if started == ERROR_ALREADY_EXISTS {
                // A session an earlier run left behind under this name.
                stop_session(&name);
                props = Properties::new(&name);
                // SAFETY: as above.
                started = unsafe { StartTraceW(&mut handle, name.as_ptr(), props.ptr()) };
            }
            if started == ERROR_ACCESS_DENIED {
                return Err("Windows needs VILauncher to run as administrator (or your account in the \"Performance Log Users\" group) to read a game's frame rate. Length and memory are tracked anyway.".to_owned());
            }
            if started != ERROR_SUCCESS {
                return Err(format!(
                    "The frame trace could not start (error {started})."
                ));
            }
            // SAFETY: the handle is the session just started; the provider id lives for the call.
            let enabled = unsafe {
                EnableTraceEx2(
                    handle,
                    &DXGI,
                    EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                    TRACE_LEVEL_INFORMATION as u8,
                    0,
                    0,
                    0,
                    std::ptr::null(),
                )
            };
            if enabled != ERROR_SUCCESS {
                stop_session(&name);
                return Err(format!(
                    "The frame trace could not listen for presents (error {enabled})."
                ));
            }

            let shared = Arc::new(Shared::default());
            // The reader thread owns one count of the Arc for the callback's pointer.
            let for_reader = shared.clone();
            let reader_name = name.clone();
            let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
            let reader = std::thread::spawn(move || {
                let mut logfile: EVENT_TRACE_LOGFILEW = unsafe { std::mem::zeroed() };
                logfile.LoggerName = reader_name.as_ptr().cast_mut();
                logfile.Anonymous1.ProcessTraceMode =
                    PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
                logfile.Anonymous2.EventRecordCallback = Some(on_event);
                logfile.Context = Arc::as_ptr(&for_reader).cast_mut().cast();
                // SAFETY: the logfile block and the name outlive the call; ProcessTrace blocks
                // here until the session is stopped, and `for_reader` outlives it.
                unsafe {
                    let opened = OpenTraceW(&mut logfile);
                    if opened.Value == u64::MAX {
                        let _ = ready_tx.send(Err("The frame trace could not be opened.".into()));
                        return;
                    }
                    let _ = ready_tx.send(Ok(()));
                    ProcessTrace(&opened, 1, std::ptr::null(), std::ptr::null());
                    CloseTrace(opened);
                }
            });
            match ready_rx.recv() {
                Ok(Ok(())) => Ok(Self {
                    shared,
                    session: name,
                    reader: Some(reader),
                }),
                other => {
                    stop_session(&name);
                    let _ = reader.join();
                    Err(match other {
                        Ok(Err(why)) => why,
                        _ => "The frame trace stopped at once.".to_owned(),
                    })
                }
            }
        }

        /// The processes whose presents count (the game and the processes it started).
        pub(crate) fn set_pids(&self, pids: &[u32]) {
            *self.shared.pids.lock().unwrap() = pids.iter().copied().collect();
        }

        /// How many presents were counted since the last call.
        pub(crate) fn take_frames(&self) -> u64 {
            self.shared.frames.swap(0, Ordering::Relaxed)
        }

        /// Ends the trace and waits for its thread.
        pub(crate) fn stop(mut self) {
            stop_session(&self.session);
            if let Some(reader) = self.reader.take() {
                let _ = reader.join();
            }
        }
    }

    impl Drop for PresentWatch {
        fn drop(&mut self) {
            // Not stopped by `stop` (a panic, an early return): the session must not outlive us.
            if self.reader.is_some() {
                stop_session(&self.session);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fps_over;
    #[cfg(windows)]
    use super::PresentWatch;

    /// Starting and stopping the trace works, or Windows says why it won't (no administrator
    /// rights); either way it neither hangs nor leaves a session behind.
    #[test]
    #[cfg(windows)]
    fn the_trace_starts_and_stops_or_says_what_it_needs() {
        let started = PresentWatch::start();
        // What the Track dialog tells the player (administrator or not) is what really happens.
        #[cfg(windows)]
        assert_eq!(started.is_ok(), crate::platform::can_trace_frames());
        match started {
            Ok(watch) => {
                watch.set_pids(&[std::process::id()]);
                std::thread::sleep(std::time::Duration::from_millis(300));
                let _ = watch.take_frames();
                watch.stop();
                // The same name pattern again: a second start works because the first ended.
                PresentWatch::start().expect("a second trace").stop();
            }
            Err(why) => assert!(why.contains("administrator"), "{why}"),
        }
    }

    #[test]
    fn frames_in_a_second_are_the_frame_rate_and_none_is_no_reading() {
        assert_eq!(fps_over(60, 1.0), Some(60.0));
        assert_eq!(fps_over(45, 1.5), Some(30.0));
        assert_eq!(fps_over(0, 1.0), None);
        assert_eq!(fps_over(10, 0.0), None);
    }
}
