//! Whether the player is using a PS pad, for the launcher.
//!
//! The launcher stops the playtime clock when the player has gone a while without touching
//! anything. It sees the keyboard, the mouse and Xbox pads itself, but a PS pad is read from HID
//! inside the game by this DLL, so only the DLL knows it is being used. [`Use`] decides what
//! counts as use; on Windows [`touch`] then leaves the time in a small named shared-memory
//! slot, [`NAME`], that the launcher reads (src-tauri/src/platform/windows.rs, `pad_stamp`).
//! The slot holds one number, the system's tick count in milliseconds, nothing else.

use crate::report::Pad;

/// How far a stick has to move from where it last counted as use. Stick noise at rest is
/// smaller than this.
const STICK_MOVED: i32 = 7000;
/// How far a trigger has to move from where it last counted as use.
const TRIGGER_MOVED: u8 = 40;
/// A stick held further than this from the centre counts as use even when it does not move:
/// XInput's own left-stick dead zone.
const STICK_HELD: i32 = 7849;
/// A trigger held further than this counts as use: XInput's own trigger threshold.
const TRIGGER_HELD: u8 = 30;

/// Tells real use of a pad from its noise.
#[derive(Default)]
pub struct Use {
    /// The last reading that counted as a change.
    last: Pad,
}

impl Use {
    /// True when this reading shows the pad in use: a button changed, a trigger or a stick
    /// moved clearly, or something is being held (a button, a trigger or a stick away from the
    /// centre, as when walking forward on a held stick).
    pub fn seen(&mut self, pad: &Pad) -> bool {
        let far = |a: i16, b: i16| (i32::from(a) - i32::from(b)).abs() > STICK_MOVED;
        let changed = pad.buttons != self.last.buttons
            || pad.left_trigger.abs_diff(self.last.left_trigger) > TRIGGER_MOVED
            || pad.right_trigger.abs_diff(self.last.right_trigger) > TRIGGER_MOVED
            || far(pad.thumb_lx, self.last.thumb_lx)
            || far(pad.thumb_ly, self.last.thumb_ly)
            || far(pad.thumb_rx, self.last.thumb_rx)
            || far(pad.thumb_ry, self.last.thumb_ry);
        if changed {
            self.last = *pad;
        }
        let held = pad.buttons != 0
            || pad.left_trigger > TRIGGER_HELD
            || pad.right_trigger > TRIGGER_HELD
            || [pad.thumb_lx, pad.thumb_ly, pad.thumb_rx, pad.thumb_ry]
                .iter()
                .any(|axis| i32::from(*axis).abs() > STICK_HELD);
        changed || held
    }
}

/// The slot's name: per desktop session, like the launcher and the game it starts.
#[cfg(windows)]
pub const NAME: &str = "Local\\VILauncherPadActivity";

/// The slot is written at most this often: the launcher looks every few seconds.
#[cfg(windows)]
const WRITE_EVERY_MS: u64 = 1000;

/// Records that the player is using a pad now. Does nothing when the slot cannot be opened.
#[cfg(windows)]
pub fn touch() {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::OnceLock;
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    // The address of the slot's number, 0 when there is none. Opened once and kept for as long
    // as the program runs.
    static SLOT: OnceLock<usize> = OnceLock::new();
    let address = *SLOT.get_or_init(|| unsafe { open() });
    if address == 0 {
        return;
    }
    // SAFETY: the address is a mapped, 8-byte aligned slot that stays mapped for the process.
    let slot = unsafe { &*(address as *const AtomicU64) };
    // SAFETY: GetTickCount64 takes no arguments.
    let now = unsafe { GetTickCount64() };
    if now.saturating_sub(slot.load(Ordering::Relaxed)) >= WRITE_EVERY_MS {
        slot.store(now, Ordering::Relaxed);
    }
}

/// Opens or creates the slot, open to every user of the session: the launcher may be running
/// as an administrator and the game not, or the other way round, and the slot holds only a time.
#[cfg(windows)]
unsafe fn open() -> usize {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Security::{
        InitializeSecurityDescriptor, SetSecurityDescriptorDacl, SECURITY_ATTRIBUTES,
        SECURITY_DESCRIPTOR,
    };
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, FILE_MAP_WRITE, PAGE_READWRITE,
    };
    let name: Vec<u16> = NAME.encode_utf16().chain(Some(0)).collect();
    let mut descriptor: SECURITY_DESCRIPTOR = std::mem::zeroed();
    let pointer = &mut descriptor as *mut SECURITY_DESCRIPTOR as *mut c_void;
    // Revision 1; a descriptor with a null DACL lets everyone open the slot.
    if InitializeSecurityDescriptor(pointer, 1) == 0
        || SetSecurityDescriptorDacl(pointer, 1, std::ptr::null(), 0) == 0
    {
        return 0;
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: pointer,
        bInheritHandle: 0,
    };
    let mapping = CreateFileMappingW(
        INVALID_HANDLE_VALUE,
        &attributes,
        PAGE_READWRITE,
        0,
        8,
        name.as_ptr(),
    );
    if mapping.is_null() {
        return 0;
    }
    MapViewOfFile(mapping, FILE_MAP_WRITE, 0, 0, 8).Value as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad() -> Pad {
        Pad::default()
    }

    #[test]
    fn a_pad_at_rest_is_not_in_use_even_when_its_sticks_jitter() {
        let mut used = Use::default();
        assert!(!used.seen(&pad()));
        for wobble in [-600i16, 450, -300, 800, 0] {
            let resting = Pad {
                thumb_lx: wobble,
                thumb_ry: -wobble,
                left_trigger: 3,
                ..pad()
            };
            assert!(!used.seen(&resting), "{wobble}");
        }
    }

    #[test]
    fn a_button_is_use_when_pressed_while_held_and_when_let_go() {
        let mut used = Use::default();
        let pressed = Pad {
            buttons: crate::report::A,
            ..pad()
        };
        assert!(used.seen(&pressed));
        assert!(used.seen(&pressed), "still held");
        assert!(used.seen(&pad()), "letting go is a change too");
        assert!(!used.seen(&pad()));
    }

    #[test]
    fn a_stick_pushed_clearly_is_use_and_so_is_holding_it_there() {
        let mut used = Use::default();
        let pushed = Pad {
            thumb_ly: 30000,
            ..pad()
        };
        assert!(used.seen(&pushed));
        assert!(used.seen(&pushed), "held away from the centre");
        assert!(used.seen(&pad()), "back to the centre");
        let nudged = Pad {
            thumb_ly: 5000,
            ..pad()
        };
        assert!(
            !used.seen(&nudged),
            "inside the dead zone and not far enough"
        );
    }

    #[test]
    fn a_trigger_pulled_is_use_and_a_light_touch_is_not() {
        let mut used = Use::default();
        assert!(!used.seen(&Pad {
            right_trigger: 12,
            ..pad()
        }));
        assert!(used.seen(&Pad {
            right_trigger: 200,
            ..pad()
        }));
        assert!(used.seen(&Pad {
            right_trigger: 200,
            ..pad()
        }));
        assert!(used.seen(&pad()));
        assert!(!used.seen(&pad()));
    }
}
