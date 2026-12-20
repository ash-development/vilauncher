use crate::session_record::{self, FpsStats, SessionRecord};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Records = BTreeMap<String, Record>;

/// The play records of every project, and how long without input counts as away (seconds, 0 =
/// never: the time is kept apart from the records because it is a setting, not a record).
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(from = "Records", into = "Records")]
pub struct History(Arc<Mutex<Records>>, Arc<AtomicU64>);

const HOUR_MS: u64 = 3_600_000;
/// How long the hour-by-hour playtime is kept: a little over a year.
const KEPT_HOURS: u64 = 400 * 24;
/// How often the watcher looks at the keyboard, the mouse and the pads.
const IDLE_TICK: Duration = Duration::from_secs(5);

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Adds `ms` of play that ended at `end_ms` (milliseconds since 1970) to the hour-by-hour log,
/// split over the hours it covers. The hours are UTC: the window groups them into the player's
/// own days, so no time zone is needed here.
fn add_hours(hours: &mut BTreeMap<u64, u32>, end_ms: u64, ms: u64) {
    add_hours_at(hours, end_ms, ms, unix_ms() / HOUR_MS);
}

/// [`add_hours`] with the clock's hour now as `now`.
fn add_hours_at(hours: &mut BTreeMap<u64, u32>, end_ms: u64, ms: u64, now: u64) {
    let mut end = end_ms;
    let mut left = ms.min(end_ms);
    while left > 0 {
        let hour = (end - 1) / HOUR_MS;
        let part = left.min(end - hour * HOUR_MS);
        let slot = hours.entry(hour).or_default();
        *slot = slot
            .saturating_add(u32::try_from(part).unwrap_or(u32::MAX))
            .min(HOUR_MS as u32);
        end -= part;
        left -= part;
    }
    // Hours past now were written while the PC's clock was ahead: they go, so that they do not
    // push every real hour out of the window kept.
    if hours.keys().next_back().is_some_and(|&newest| newest > now) {
        hours.retain(|&hour, _| hour <= now);
    }
    if let Some(&newest) = hours.keys().next_back() {
        *hours = hours.split_off(&newest.saturating_sub(KEPT_HOURS));
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Record {
    total_ms: u64,
    session_ms: u64,
    samples: u64,
    mean_fps: f64,
    latest_fps: Option<f64>,
    #[serde(default)]
    all_sessions: Option<FpsAverage>,
    #[serde(default)]
    without_exact_60: FpsAverage,
    #[serde(skip)]
    started: Option<Instant>,
    /// This session's readings: seconds since it started, and the frame rate.
    #[serde(skip)]
    readings: Vec<(f64, f64)>,
    /// The last sessions, measured (session_record.rs), newest last.
    #[serde(default, skip_serializing_if = "VecDeque::is_empty")]
    sessions: VecDeque<SessionRecord>,
    /// What each of those sessions added to the two running averages, by the session's start,
    /// so removing one takes out exactly its readings (sessions from before this was kept have
    /// none: see `History::delete_session`).
    #[serde(default, skip_serializing_if = "VecDeque::is_empty")]
    parts: VecDeque<SessionPart>,
    /// The live session's own share of the two averages.
    #[serde(skip)]
    session_all: FpsAverage,
    #[serde(skip)]
    session_without_exact_60: FpsAverage,
    /// Milliseconds played in each hour (UTC hours since 1970), for "the last two weeks" and the
    /// playtime chart. It outlives the sessions above, which are only the last few.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    hours: BTreeMap<u64, u32>,
    /// The player went away and the clock is stopped until they are back (`History::apply_idle`).
    #[serde(skip)]
    paused: bool,
}

/// One finished session's share of a project's two running frame-rate averages.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct SessionPart {
    at: u64,
    all: FpsAverage,
    without_exact_60: FpsAverage,
}

impl Record {
    fn average(&self) -> FpsAverage {
        // Older versions saved only the most recent session and its sample count.
        self.all_sessions.unwrap_or(FpsAverage {
            samples: self.samples,
            mean: self.mean_fps,
        })
    }

    /// Adds `ms` of play that ended at `end_ms` to the total, the session and the hours.
    fn add_play(&mut self, ms: u64, end_ms: u64) {
        self.total_ms = self.total_ms.saturating_add(ms);
        // One Play is one session across the F1 menu's restarts: its starts add up.
        self.session_ms = self.session_ms.saturating_add(ms);
        add_hours(&mut self.hours, end_ms, ms);
    }

    fn snapshot(&self, now: Instant) -> Self {
        let mut record = self.clone();
        if let Some(started) = record.started.take() {
            let ms = now.saturating_duration_since(started).as_millis() as u64;
            record.add_play(ms, unix_ms());
        }
        record
    }

    fn selected_average(&self, include_exact_60: bool) -> Option<f64> {
        let avg = if include_exact_60 {
            self.average()
        } else {
            self.without_exact_60
        };
        (avg.samples > 0).then_some(avg.mean)
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct FpsAverage {
    samples: u64,
    mean: f64,
}

impl FpsAverage {
    fn observe(&mut self, value: f64) {
        self.samples += 1;
        self.mean += (value - self.mean) / self.samples as f64;
    }

    /// The average with `part`'s readings taken out (the inverse of `observe`, reading by reading).
    fn without(self, part: FpsAverage) -> FpsAverage {
        let samples = self.samples.saturating_sub(part.samples);
        if samples == 0 {
            return FpsAverage::default();
        }
        let sum =
            self.mean * self.samples as f64 - part.mean * part.samples.min(self.samples) as f64;
        FpsAverage {
            samples,
            mean: (sum / samples as f64).max(0.0),
        }
    }
}

pub struct ProfileStats {
    pub playtime: String,
    /// The same playtime in seconds, to sort by.
    pub playtime_secs: u64,
    /// The playtime of the last 14 days, written like `playtime`.
    pub recent: String,
    /// When the game was last played, in seconds since 1970 (to the hour for older records).
    pub last_played: Option<u64>,
    /// Seconds played in each hour of the last [`CHART_DAYS`] days: (UTC hour since 1970, seconds).
    pub hours: Vec<(u64, u32)>,
    pub average_fps: Option<f64>,
    #[cfg(test)]
    pub latest_fps: Option<f64>,
    #[cfg(test)]
    pub playing: bool,
}

/// How many days the playtime chart reaches back, and what "recently" means for the playtime.
pub const CHART_DAYS: u64 = 84;
const RECENT_DAYS: u64 = 14;

impl From<Records> for History {
    fn from(records: Records) -> Self {
        Self(Arc::new(Mutex::new(records)), Arc::default())
    }
}

impl From<History> for Records {
    fn from(history: History) -> Self {
        let records = history.0.lock().unwrap();
        let now = Instant::now();
        records
            .iter()
            .map(|(key, record)| (key.clone(), record.snapshot(now)))
            .collect()
    }
}

impl History {
    pub fn start(&self, key: String) -> Session {
        let mut records = self.0.lock().unwrap();
        let record = records.entry(key.clone()).or_default();
        *record = Record {
            total_ms: record.total_ms,
            all_sessions: Some(record.average()),
            without_exact_60: record.without_exact_60,
            started: Some(Instant::now()),
            sessions: std::mem::take(&mut record.sessions),
            parts: std::mem::take(&mut record.parts),
            hours: std::mem::take(&mut record.hours),
            ..Record::default()
        };
        drop(records);
        let over = Arc::new(AtomicBool::new(false));
        watch_idle(self.clone(), key.clone(), over.clone());
        Session {
            history: self.clone(),
            key,
            at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            starts: 1,
            exit: None,
            ended_by_launcher: false,
            peak: crate::platform::ProcessPeak::default(),
            tel: None,
            diag: None,
            over,
        }
    }

    /// How long without input counts as away, in seconds; 0 counts every second of the game's
    /// running. Takes effect at the watcher's next look, in a Play already running too.
    pub fn set_idle_cutoff(&self, seconds: u64) {
        self.1.store(seconds, Ordering::Relaxed);
    }

    /// Stops or restarts the clock of a project's live Play: `idle` is how long the player has
    /// done nothing (`None`: not known, so they are there), `cutoff` how long counts as away.
    /// The time since their last input is not played time, so it is taken off when they leave.
    fn apply_idle(&self, key: &str, cutoff: Duration, idle: Option<Duration>) {
        let mut records = self.0.lock().unwrap();
        let Some(record) = records.get_mut(key) else {
            return;
        };
        let away = idle.filter(|idle| !cutoff.is_zero() && *idle >= cutoff);
        if let Some(idle) = away {
            if let Some(started) = record.started.take() {
                let ms = started.elapsed().saturating_sub(idle).as_millis() as u64;
                record.add_play(ms, unix_ms().saturating_sub(idle.as_millis() as u64));
                record.paused = true;
                // Readings taken while the player was already away are timed past the played
                // time: they would make the session's readings outrun its length.
                let played = record.session_ms as f64 / 1000.0;
                record.readings.retain(|(at, _)| *at <= played);
            }
        } else if record.paused {
            record.paused = false;
            record.started.get_or_insert_with(Instant::now);
        }
    }

    /// The measured sessions of a project, newest last (at most `session_record::KEPT`).
    pub fn sessions(&self, key: &str) -> Vec<SessionRecord> {
        self.0
            .lock()
            .unwrap()
            .get(key)
            .map(|record| record.sessions.iter().cloned().collect())
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub fn averages(&self, include_exact_60: bool) -> BTreeMap<String, f64> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(key, record)| {
                record
                    .selected_average(include_exact_60)
                    .map(|fps| (key.clone(), fps))
            })
            .collect()
    }

    /// Removes the session that started at `at` from a project's history, and its readings from
    /// the personal frame-rate average. Exact for a session recorded since each one's share was
    /// kept. An older one only has its readings after the 2-minute warm-up on record: those come
    /// out, and when nothing else is left but what its own warm-up could have added, the average
    /// is cleared. Playtime is not changed: the game did run. False when there is no such session.
    pub fn delete_session(&self, key: &str, at: u64) -> bool {
        let mut records = self.0.lock().unwrap();
        let Some(record) = records.get_mut(key) else {
            return false;
        };
        let Some(index) = record.sessions.iter().position(|s| s.at == at) else {
            return false;
        };
        let removed = record
            .sessions
            .remove(index)
            .expect("the index was just found");
        if let Some(i) = record.parts.iter().position(|part| part.at == at) {
            let part = record.parts.remove(i).expect("the index was just found");
            record.all_sessions = Some(record.average().without(part.all));
            record.without_exact_60 = record.without_exact_60.without(part.without_exact_60);
        } else if let Some(fps) = &removed.fps {
            let part = FpsAverage {
                samples: u64::from(fps.n),
                mean: fps.avg,
            };
            // The readings of the session's first two minutes were never kept apart: at most
            // this many are left over, at the reading interval the session measured.
            let warm_up = (WARM_UP_SECONDS.min(removed.len as f64) / fps.iv.unwrap_or(1.0).max(0.1))
                .ceil() as u64;
            let others_measured = record.sessions.iter().any(|s| s.fps.is_some());
            let settle = |average: FpsAverage| {
                let rest = average.without(part);
                if !others_measured && rest.samples <= warm_up + warm_up / 10 + 2 {
                    FpsAverage::default()
                } else {
                    rest
                }
            };
            record.all_sessions = Some(settle(record.average()));
            record.without_exact_60 = settle(record.without_exact_60);
        }
        true
    }

    pub fn reset_fps(&self, key: &str) {
        if let Some(record) = self.0.lock().unwrap().get_mut(key) {
            record.all_sessions = Some(FpsAverage::default());
            record.without_exact_60 = FpsAverage::default();
            // Missing shares mean legacy sessions still counted in the average. Keep an
            // explicit zero share for each retained session so deletion can't subtract it again.
            record.parts = record
                .sessions
                .iter()
                .map(|session| SessionPart {
                    at: session.at,
                    ..Default::default()
                })
                .collect();
            record.session_all = FpsAverage::default();
            record.session_without_exact_60 = FpsAverage::default();
        }
    }

    pub fn profile(&self, key: &str, include_exact_60: bool) -> Option<ProfileStats> {
        let records = self.0.lock().unwrap();
        let record = records.get(key)?;
        let live = record.snapshot(Instant::now());
        let this_hour = unix_ms() / HOUR_MS;
        let recent_ms: u64 = live
            .hours
            .range(this_hour.saturating_sub(RECENT_DAYS * 24 - 1)..)
            .map(|(_, ms)| u64::from(*ms))
            .sum();
        let last_session = live.sessions.back().map(|s| s.at + s.len);
        let last_hour = live.hours.keys().next_back().map(|hour| hour * 3600 + 3599);
        Some(ProfileStats {
            playtime: duration(live.total_ms),
            playtime_secs: live.total_ms / 1000,
            recent: duration(recent_ms),
            last_played: last_session.max(last_hour),
            hours: live
                .hours
                .range(this_hour.saturating_sub(CHART_DAYS * 24)..)
                .map(|(hour, ms)| (*hour, (*ms / 1000).max(1)))
                .collect(),
            average_fps: record.selected_average(include_exact_60),
            #[cfg(test)]
            latest_fps: record.latest_fps,
            #[cfg(test)]
            playing: record.started.is_some(),
        })
    }
}

fn duration(ms: u64) -> String {
    let seconds = ms / 1000;
    match seconds {
        0 => "<1s".into(),
        1..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        _ => format!("{}h {}m", seconds / 3600, seconds / 60 % 60),
    }
}

/// One Play: every start of the game in it (the F1 menu restarts it), until it is finished.
pub struct Session {
    history: History,
    key: String,
    /// When it started, in seconds since 1970.
    at: u64,
    starts: u32,
    /// How the last start ended.
    exit: Option<std::process::ExitStatus>,
    /// The launcher ended the last start (the F1 menu's restart), not the game or the player.
    ended_by_launcher: bool,
    /// The most memory the game used over every start.
    peak: crate::platform::ProcessPeak,
    /// The build's own telemetry and diagnostics, filled from its lines while it runs
    /// (telemetry.rs); `None` until something is known. `tel.dips` is set at the end.
    pub tel: Option<session_record::Telemetry>,
    pub diag: Option<session_record::Diag>,
    /// Set when the Play is over, so its idle watcher ends.
    over: Arc<AtomicBool>,
}

/// Looks every few seconds whether the player is still there, for as long as the Play runs: with
/// no keyboard, mouse or Xbox pad input for the cutoff, the clock stops (and the time since their
/// last input comes off), and it starts again when they are back. A pad that plays through the
/// launcher's bridge is not seen, so the cutoff is a setting, and it is long.
fn watch_idle(history: History, key: String, over: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let mut pads = crate::platform::PadActivity::new();
        let mut pad_used = Instant::now();
        loop {
            std::thread::sleep(IDLE_TICK);
            if over.load(Ordering::Relaxed) {
                break;
            }
            if pads.moved() {
                pad_used = Instant::now();
            }
            let cutoff = Duration::from_secs(history.1.load(Ordering::Relaxed));
            let idle = crate::platform::input_idle().map(|keys| keys.min(pad_used.elapsed()));
            history.apply_idle(&key, cutoff, idle);
        }
    });
}

/// What the Play's end adds to its record: everything not measured from the game's output.
pub struct Finish {
    pub stopped_by_player: bool,
    pub through_runner: bool,
    /// The record with the PC, the build and the launch configuration filled in.
    pub record: SessionRecord,
}

impl Session {
    /// The game started again within this Play (after the F1 menu's restart).
    pub fn restarted(&mut self) {
        self.starts += 1;
        let mut records = self.history.0.lock().unwrap();
        if let Some(record) = records.get_mut(&self.key) {
            record.paused = false;
            record.started.get_or_insert_with(Instant::now);
        }
    }

    /// One start of the game ended: `exit` is its status (None when it could not be read),
    /// `by_launcher` whether the launcher closed it, `peak` the memory it used at most.
    pub fn process_ended(
        &mut self,
        exit: Option<std::process::ExitStatus>,
        by_launcher: bool,
        peak: crate::platform::ProcessPeak,
    ) {
        self.stop_clock();
        self.exit = exit;
        self.ended_by_launcher = by_launcher;
        self.peak.merge(peak);
    }

    /// Ends the Play: keeps its record with the project's last ones, and returns it.
    pub fn finish(self, finish: Finish) -> SessionRecord {
        self.stop_clock();
        let mut records = self.history.0.lock().unwrap();
        let record = records.get_mut(&self.key).unwrap();
        let exit = self.exit.as_ref().map(session_record::ProcessExit::of);
        let report = fps_report(&record.readings);
        let mut out = SessionRecord {
            at: self.at,
            len: record.session_ms / 1000,
            exit: session_record::classify(
                exit,
                finish.stopped_by_player,
                self.ended_by_launcher,
                finish.through_runner,
            ),
            code: exit.and_then(|e| e.code),
            signal: exit.and_then(|e| e.signal),
            starts: self.starts,
            ..finish.record
        };
        if self.tel.is_some() {
            out.tel = self.tel.clone();
        }
        if self.diag.is_some() {
            out.diag = self.diag.clone();
        }
        // A runner's process is not the game's: its memory says nothing.
        if !finish.through_runner {
            let vram = self.peak.vram_bytes.map(session_record::gb);
            out.mem = session_record::MemPeak {
                ram: self.peak.ram_bytes.map(session_record::gb),
                vram,
                vlim: session_record::vram_limit(vram, out.vram.map(f64::from)),
            };
        }
        if let Some(report) = &report {
            out.tel.get_or_insert_with(Default::default).dips = Some(report.dips);
        }
        out.fps = report.map(|report| report.stats);
        out.tidy();
        record.sessions.push_back(out.clone());
        while record.sessions.len() > session_record::KEPT {
            record.sessions.pop_front();
        }
        record.parts.push_back(SessionPart {
            at: self.at,
            all: record.session_all,
            without_exact_60: record.session_without_exact_60,
        });
        while record.parts.len() > session_record::KEPT {
            record.parts.pop_front();
        }
        // Dropping the session stops its clock, which takes the lock again.
        drop(records);
        out
    }

    pub fn observe(&self, line: &str) {
        if let Some(value) = renderer_fps(line) {
            self.observe_fps(value);
        }
    }

    /// One frame-rate reading: from the build's own line (`observe`), or measured from outside
    /// for a program the player started (present_fps.rs).
    pub fn observe_fps(&self, value: f64) {
        {
            let mut records = self.history.0.lock().unwrap();
            let record = records.get_mut(&self.key).unwrap();
            // The player is away (the clock is stopped): a pause menu's frame rate is not play.
            if record.paused {
                return;
            }
            let mut avg = record.average();
            avg.observe(value);
            record.all_sessions = Some(avg);
            record.session_all.observe(value);
            if value != 60.0 {
                record.without_exact_60.observe(value);
                record.session_without_exact_60.observe(value);
            }
            record.samples += 1;
            record.mean_fps += (value - record.mean_fps) / record.samples as f64;
            record.latest_fps = Some(value);
            // Timed in play time, summed over the starts: so the warm-up is the first 2 min played,
            // and no reading is later than the session's length.
            let at = record.session_ms as f64 / 1000.0
                + record.started.map_or(0.0, |s| s.elapsed().as_secs_f64());
            record.readings.push((at, value));
        }
    }

    pub fn stop_clock(&self) {
        let mut records = self.history.0.lock().unwrap();
        let record = records.get_mut(&self.key).unwrap();
        *record = record.snapshot(Instant::now());
        // The game is not running: nothing to start the clock again for when the player returns.
        record.paused = false;
    }

    pub fn summary(&self) -> String {
        let records = self.history.0.lock().unwrap();
        let record = &records[&self.key];
        let fps = if record.samples == 0 {
            "FPS unavailable (no renderer readings)".into()
        } else {
            format!(
                "{:.1} FPS average across {} renderer readings",
                record.mean_fps, record.samples
            )
        };
        let mut summary = format!("Session playtime {} · {fps}", duration(record.session_ms));
        if let Some(report) = session_report(&record.readings) {
            summary.push('\n');
            summary.push_str(&report);
        }
        summary
    }
}

/// The readings taken while the first shaders compile, left out of the report (as KLBF Lab's
/// shared measurement method leaves out the start).
const WARM_UP_SECONDS: f64 = 120.0;

/// The frame-rate bands of the report, highest first: (lowest fps in the band, its name).
const BANDS: &[(f64, &str)] = &[
    (60.0, "60+"),
    (30.0, "30-60"),
    (20.0, "20-30"),
    (10.0, "10-20"),
    (5.0, "5-10"),
    (0.0, "under 5 (freezes)"),
];

/// A session's frame rate, measured (see [`session_report`]), with what its text needs.
struct FpsReport {
    stats: FpsStats,
    /// Readings in each band of `BANDS`.
    counts: Vec<usize>,
    whole_session: bool,
    /// Unrounded, for the text.
    average: f64,
    median: f64,
    p5: f64,
    p1: f64,
    /// Readings under half the median.
    dips: u32,
}

/// Shares in percent that sum to exactly 100 (largest remainder), for counts summing to `total`.
fn percentages(counts: &[usize], total: usize) -> Vec<u32> {
    if total == 0 {
        return vec![0; counts.len()];
    }
    let exact: Vec<f64> = counts
        .iter()
        .map(|c| *c as f64 * 100.0 / total as f64)
        .collect();
    let mut shares: Vec<u32> = exact.iter().map(|e| e.floor() as u32).collect();
    let left = 100u32.saturating_sub(shares.iter().sum::<u32>());
    let mut order: Vec<usize> = (0..counts.len()).collect();
    order.sort_by(|a, b| {
        (exact[*b] - exact[*b].floor())
            .total_cmp(&(exact[*a] - exact[*a].floor()))
            .then(a.cmp(b))
    });
    for i in order.into_iter().take(left as usize) {
        shares[i] += 1;
    }
    shares
}

/// The median of sorted, non-empty `values`.
fn median_of(values: &[f64]) -> f64 {
    let count = values.len();
    if count % 2 == 1 {
        values[count / 2]
    } else {
        (values[count / 2 - 1] + values[count / 2]) / 2.0
    }
}

fn one_decimal(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// The frame rate of a session's readings (seconds since its start, fps): the readings after the
/// warm-up when later ones exist, else all of them. `None` without readings.
fn fps_report(readings: &[(f64, f64)]) -> Option<FpsReport> {
    let after: Vec<(f64, f64)> = readings
        .iter()
        .copied()
        .filter(|(at, _)| *at >= WARM_UP_SECONDS)
        .collect();
    let whole_session = after.is_empty();
    let used = if whole_session {
        readings.to_vec()
    } else {
        after
    };
    if used.is_empty() {
        return None;
    }
    let mut values: Vec<f64> = used.iter().map(|(_, fps)| *fps).collect();
    values.sort_by(f64::total_cmp);
    let count = values.len();
    // The value under which that share of the readings falls (nearest rank).
    let low = |share: f64| values[((count as f64 * share).ceil() as usize).clamp(1, count) - 1];
    let median = median_of(&values);
    let average = values.iter().sum::<f64>() / count as f64;
    let mut counts = Vec::new();
    let mut above = f64::INFINITY;
    for (floor, _) in BANDS {
        counts.push(
            values
                .iter()
                .filter(|fps| **fps >= *floor && **fps < above)
                .count(),
        );
        above = *floor;
    }
    // The renderer's reading interval, as measured: the median gap between readings.
    let mut times: Vec<f64> = used.iter().map(|(at, _)| *at).collect();
    times.sort_by(f64::total_cmp);
    let mut gaps: Vec<f64> = times
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|gap| *gap > 0.0)
        .collect();
    gaps.sort_by(f64::total_cmp);
    let iv = (!gaps.is_empty()).then(|| (median_of(&gaps) * 100.0).round() / 100.0);
    let dips = values.iter().filter(|fps| **fps < median * 0.5).count() as u32;
    let (p5, p1) = (low(0.05), low(0.01));
    Some(FpsReport {
        stats: FpsStats {
            n: count as u32,
            t0: times[0].max(0.0) as u64,
            t1: times[count - 1].max(0.0) as u64,
            avg: one_decimal(average),
            med: one_decimal(median),
            p5: one_decimal(p5),
            p1: one_decimal(p1),
            bands: percentages(&counts, count),
            iv,
        },
        counts,
        whole_session,
        average,
        median,
        p5,
        p1,
        dips,
    })
}

impl FpsReport {
    fn text(&self) -> String {
        let count = self.stats.n as usize;
        let note = if self.whole_session {
            "whole session, shorter than 2 min"
        } else {
            "after the first 2 min"
        };
        let bands: Vec<String> = BANDS
            .iter()
            .zip(&self.counts)
            .filter(|(_, inside)| **inside > 0)
            .map(|((_, name), inside)| format!("{name} {}%", (inside * 100 + count / 2) / count))
            .collect();
        format!(
            "Frame rate ({note}, {count} readings): average {:.1}, median {:.1}, 5% low {:.1}, 1% low {:.1} · time in each band: {}",
            self.average,
            self.median,
            self.p5,
            self.p1,
            bands.join(", ")
        )
    }
}

/// A session's frame rate the way KLBF Lab's shared method reports it, so numbers from
/// different builds can be compared: the average, median, 5 % low and 1 % low, and the share
/// of readings in each band. The first two minutes are left out when later readings exist.
/// `None` without readings.
fn session_report(readings: &[(f64, f64)]) -> Option<String> {
    fps_report(readings).map(|report| report.text())
}

impl Drop for Session {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        self.stop_clock();
    }
}

// Both plain and ANSI-colored tracing prefixes end in whitespace before the FPS value.
pub(crate) fn renderer_fps(line: &str) -> Option<f64> {
    let (prefix, rest) = line.split_once(" fps, ")?;
    if !prefix.contains("victory_gpu::host") {
        return None;
    }
    let (ms, _) = rest.split_once(" ms/frame")?;
    let ms: f64 = ms.parse().ok()?;
    let fps: f64 = prefix.split_whitespace().next_back()?.parse().ok()?;
    (ms.is_finite() && ms >= 0.0 && fps.is_finite() && fps >= 0.0).then_some(fps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn checkpoints_include_live_time_once_and_totals_survive_relaunch() {
        let history = History::default();
        let session = history.start("scarlett".into());
        history
            .0
            .lock()
            .unwrap()
            .get_mut("scarlett")
            .unwrap()
            .started = Some(Instant::now() - Duration::from_secs(90));
        session.observe("\x1b[2mvictory_gpu::host\x1b[0m\x1b[2m:\x1b[0m 12.4 fps, 80.5 ms/frame (42.2 preparing)");
        let live = history.profile("scarlett", true).unwrap();
        assert!(live.playing);
        assert_eq!(live.playtime, "1m");
        assert_eq!(live.latest_fps, Some(12.4));
        let checkpoint = serde_json::to_string(&history).unwrap();
        let restored: History = serde_json::from_str(&checkpoint).unwrap();
        assert!(!restored.profile("scarlett", true).unwrap().playing);
        assert!(restored.profile("unplayed", true).is_none());
        session.stop_clock();
        let ms = history.0.lock().unwrap()["scarlett"].total_ms;
        drop(session);
        assert_eq!(history.0.lock().unwrap()["scarlett"].total_ms, ms);
        let next = restored.start("scarlett".into());
        assert_eq!(restored.profile("scarlett", true).unwrap().latest_fps, None);
        drop(next);
        assert_eq!(restored.profile("scarlett", true).unwrap().playtime, "1m");
        assert_eq!(
            restored.profile("scarlett", true).unwrap().average_fps,
            Some(12.4)
        );
    }

    #[test]
    fn an_hour_from_a_clock_set_ahead_does_not_push_the_real_ones_out() {
        let now = 1_000_000;
        let mut hours = BTreeMap::new();
        // Played while the clock was two years ahead.
        add_hours_at(
            &mut hours,
            (now + 2 * 365 * 24) * HOUR_MS,
            60_000,
            now + 2 * 365 * 24,
        );
        // The clock is right again: the next play is kept, the future hour goes.
        add_hours_at(&mut hours, now * HOUR_MS + 30 * 60_000, 30 * 60_000, now);
        assert_eq!(hours.keys().copied().collect::<Vec<_>>(), [now]);
        add_hours_at(&mut hours, (now + 1) * HOUR_MS + 60_000, 60_000, now + 1);
        assert_eq!(hours.len(), 2);
    }

    #[test]
    fn play_is_split_over_the_hours_it_covers_and_old_hours_are_dropped() {
        let mut hours = BTreeMap::new();
        // 90 minutes ending 30 minutes into hour 100: 30 min there, 60 in hour 99, none before.
        add_hours(&mut hours, 100 * HOUR_MS + 30 * 60_000, 90 * 60_000);
        assert_eq!(hours[&100], 30 * 60_000);
        assert_eq!(hours[&99], HOUR_MS as u32);
        assert_eq!(hours.len(), 2);
        // Play ending exactly on the hour belongs to the hour that just ended.
        let mut exact = BTreeMap::new();
        add_hours(&mut exact, 50 * HOUR_MS, 10 * 60_000);
        assert_eq!(exact.keys().copied().collect::<Vec<_>>(), [49]);
        // An hour can never hold more than an hour.
        add_hours(&mut hours, 100 * HOUR_MS + 30 * 60_000, 30 * 60_000);
        add_hours(&mut hours, 100 * HOUR_MS + 30 * 60_000, 30 * 60_000);
        assert_eq!(hours[&100], HOUR_MS as u32);
        // Only a little over a year is kept, counted back from the newest hour.
        add_hours(&mut hours, (100 + KEPT_HOURS + 5) * HOUR_MS, 60_000);
        assert!(!hours.contains_key(&99));
        assert!(hours.contains_key(&(100 + KEPT_HOURS + 4)));
        // Nothing to add, nothing stored.
        let mut none = BTreeMap::new();
        add_hours(&mut none, 0, 5_000);
        add_hours(&mut none, 5_000, 0);
        assert!(none.is_empty());
    }

    #[test]
    fn live_play_shows_in_recent_playtime_hours_and_last_played_and_survives_a_relaunch() {
        let history = History::default();
        let session = history.start("scarlett".into());
        history
            .0
            .lock()
            .unwrap()
            .get_mut("scarlett")
            .unwrap()
            .started = Some(Instant::now() - Duration::from_secs(600));
        let live = history.profile("scarlett", true).unwrap();
        assert_eq!(live.playtime, "10m");
        assert_eq!(live.recent, "10m");
        assert_eq!(live.playtime_secs, 600);
        // Each hour's share rounds down to whole seconds, so a Play over a boundary can lose one.
        let seconds: u64 = live.hours.iter().map(|(_, s)| u64::from(*s)).sum();
        assert!((598..=601).contains(&seconds), "{seconds}");
        let now = unix_ms() / 1000;
        assert!(live
            .last_played
            .is_some_and(|at| at + 3600 >= now && at <= now + 3600));
        drop(session);
        let restored: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        let again = restored.profile("scarlett", true).unwrap();
        assert_eq!(again.recent, "10m");
        // Records saved before the hours were kept have a total and no hours.
        let old: History =
            serde_json::from_str(r#"{"a":{"total_ms":7200000,"session_ms":0,"samples":0,"mean_fps":0.0,"latest_fps":null}}"#)
                .unwrap();
        let old = old.profile("a", true).unwrap();
        assert_eq!(old.playtime, "2h 0m");
        assert_eq!(old.recent, "<1s");
        assert!(old.hours.is_empty() && old.last_played.is_none());
    }

    #[test]
    fn the_clock_stops_when_the_player_is_away_and_takes_the_idle_time_off() {
        let history = History::default();
        let session = history.start("scarlett".into());
        let minute = Duration::from_secs(60);
        history
            .0
            .lock()
            .unwrap()
            .get_mut("scarlett")
            .unwrap()
            .started = Some(Instant::now() - 40 * minute);
        // 40 minutes in, the last input was 25 minutes ago and 15 minutes count as away.
        history.apply_idle("scarlett", 15 * minute, Some(25 * minute));
        let paused = history.profile("scarlett", true).unwrap();
        assert!(!paused.playing);
        assert_eq!(paused.playtime, "15m");
        // Still away: the clock stays stopped and nothing more is added.
        history.apply_idle("scarlett", 15 * minute, Some(30 * minute));
        assert_eq!(history.profile("scarlett", true).unwrap().playtime, "15m");
        // Back: the clock runs again.
        history.apply_idle("scarlett", 15 * minute, Some(Duration::from_secs(2)));
        assert!(history.profile("scarlett", true).unwrap().playing);
        // The game ends while they are away: coming back must not start the clock.
        history.apply_idle("scarlett", 15 * minute, Some(20 * minute));
        session.stop_clock();
        history.apply_idle("scarlett", 15 * minute, Some(Duration::from_secs(1)));
        assert!(!history.profile("scarlett", true).unwrap().playing);
    }

    #[test]
    fn readings_while_away_are_not_play() {
        let history = History::default();
        let session = history.start("scarlett".into());
        let minute = Duration::from_secs(60);
        let record = |f: &dyn Fn(&mut Record)| {
            f(history.0.lock().unwrap().get_mut("scarlett").unwrap());
        };
        record(&|r| r.started = Some(Instant::now() - 40 * minute));
        // Readings at 10 min of play and, already away, at 30 min.
        record(&|r| r.readings = vec![(600.0, 50.0), (1800.0, 20.0)]);
        history.apply_idle("scarlett", 15 * minute, Some(25 * minute));
        // 15 minutes were played: the reading timed past them goes.
        record(&|r| assert_eq!(r.readings, vec![(600.0, 50.0)]));
        // Away: a pause menu's frame rate is not recorded.
        session.observe_fps(144.0);
        record(&|r| {
            assert_eq!(r.readings.len(), 1);
            assert_eq!(r.session_all.samples, 0);
        });
        // Back: readings count again.
        history.apply_idle("scarlett", 15 * minute, Some(Duration::from_secs(1)));
        session.observe_fps(60.0);
        record(&|r| assert_eq!(r.readings.len(), 2));
    }

    #[test]
    fn a_cutoff_of_zero_or_an_unknown_idle_time_never_stops_the_clock() {
        let history = History::default();
        let _session = history.start("scarlett".into());
        let hour = Duration::from_secs(3600);
        history.apply_idle("scarlett", Duration::ZERO, Some(hour));
        assert!(history.profile("scarlett", true).unwrap().playing);
        history.apply_idle("scarlett", hour / 4, None);
        assert!(history.profile("scarlett", true).unwrap().playing);
        history.set_idle_cutoff(900);
        assert_eq!(history.1.load(Ordering::Relaxed), 900);
    }

    #[test]
    fn older_readings_and_new_sessions_are_sample_weighted_and_reset_independently() {
        let history: History = serde_json::from_str(r#"{"a":{"total_ms":120000,"session_ms":10000,"samples":3,"mean_fps":20.0,"latest_fps":22.0}}"#).unwrap();
        assert_eq!(history.averages(true)["a"], 20.0);
        let b = history.start("b".into());
        b.observe("victory_gpu::host: 50 fps, 20 ms/frame");
        let a = history.start("a".into());
        a.observe("victory_gpu::host: 60 fps, 16.7 ms/frame");
        assert_eq!(history.averages(true)["a"], 30.0);
        history.reset_fps("a");
        let reloaded: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        assert!(!reloaded.averages(true).contains_key("a"));
        assert_eq!(reloaded.averages(true)["b"], 50.0);
        assert_eq!(reloaded.profile("a", true).unwrap().playtime, "2m");
        a.observe("victory_gpu::host: 40 fps, 25 ms/frame");
        assert_eq!(history.averages(true)["a"], 40.0);
        assert!(a
            .summary()
            .contains("50.0 FPS average across 2 renderer readings"));
        drop(a);
        drop(history.start("a".into()));
        assert_eq!(history.averages(true)["a"], 40.0);
    }

    #[test]
    fn exact_filter_is_reversible_and_never_guesses_from_legacy_means() {
        let old: History = serde_json::from_str(r#"{"p":{"total_ms":1000,"session_ms":1000,"samples":2,"mean_fps":45.0,"latest_fps":60.0}}"#).unwrap();
        assert_eq!(old.averages(true)["p"], 45.0);
        assert!(old.averages(false).is_empty());
        let session = old.start("p".into());
        session.observe("victory_gpu::host: 60.0 fps, 16.7 ms/frame");
        assert!(old.averages(false).is_empty());
        for sample in [59.9, 60.1, 30.0] {
            session.observe(&format!("victory_gpu::host: {sample} fps, 16.7 ms/frame"));
        }
        assert_eq!(old.profile("p", false).unwrap().average_fps, Some(50.0));
        assert_eq!(old.averages(true)["p"], 50.0);
        drop(session);
        let next = old.start("p".into());
        next.observe("victory_gpu::host: 60 fps, 16.7 ms/frame");
        let restored: History =
            serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        assert_eq!(restored.averages(false)["p"], 50.0);
        assert!(restored.averages(true)["p"] > 51.0);
        restored.reset_fps("p");
        assert!(restored.averages(false).is_empty() && restored.averages(true).is_empty());
    }

    #[test]
    fn the_session_report_leaves_out_the_warm_up_and_gives_lows_and_bands() {
        assert_eq!(session_report(&[]), None);
        // Warm-up readings (1 fps) are left out once later ones exist.
        let mut readings: Vec<(f64, f64)> = (0..10).map(|i| (i as f64 * 5.0, 1.0)).collect();
        readings.extend((0..100).map(|i| (130.0 + i as f64 * 5.0, if i < 2 { 4.0 } else { 40.0 })));
        let report = session_report(&readings).unwrap();
        assert!(
            report.starts_with("Frame rate (after the first 2 min, 100 readings):"),
            "{report}"
        );
        assert!(report.contains("average 39.3, median 40.0"), "{report}");
        assert!(report.contains("5% low 40.0, 1% low 4.0"), "{report}");
        assert!(
            report.contains("30-60 98%, under 5 (freezes) 2%"),
            "{report}"
        );
        // A short session keeps all of its readings, and says so.
        let short = session_report(&[(1.0, 10.0), (6.0, 20.0)]).unwrap();
        assert!(
            short.contains("whole session, shorter than 2 min, 2 readings"),
            "{short}"
        );
        assert!(short.contains("median 15.0"), "{short}");
    }

    #[test]
    fn the_structured_report_matches_the_text_and_measures_the_interval() {
        assert!(fps_report(&[]).is_none());
        let mut readings: Vec<(f64, f64)> = (0..10).map(|i| (i as f64 * 5.0, 1.0)).collect();
        readings.extend((0..100).map(|i| (130.0 + i as f64 * 5.0, if i < 2 { 4.0 } else { 40.0 })));
        let report = fps_report(&readings).unwrap();
        let stats = &report.stats;
        assert_eq!((stats.n, stats.t0, stats.t1), (100, 130, 625));
        assert_eq!(
            (stats.avg, stats.med, stats.p5, stats.p1),
            (39.3, 40.0, 40.0, 4.0)
        );
        assert_eq!(stats.bands, vec![0, 98, 0, 0, 0, 2]);
        assert_eq!(stats.iv, Some(5.0));
        assert_eq!(report.dips, 2);
        assert!(stats.p1 <= stats.p5 && stats.p5 <= stats.med);
        // Short sessions keep every reading; one reading has no interval.
        let one = fps_report(&[(3.0, 25.0)]).unwrap();
        assert_eq!(
            (one.stats.n, one.stats.iv, one.whole_session),
            (1, None, true)
        );
        // Bands always sum to 100, where rounding each would not.
        let thirds: Vec<(f64, f64)> = [70.0, 45.0, 25.0]
            .iter()
            .enumerate()
            .map(|(i, fps)| (i as f64, *fps))
            .collect();
        let bands = fps_report(&thirds).unwrap().stats.bands;
        assert_eq!(bands.iter().sum::<u32>(), 100, "{bands:?}");
        assert_eq!(
            percentages(&[1, 1, 1, 0, 0, 0], 3),
            vec![34, 33, 33, 0, 0, 0]
        );
        assert_eq!(percentages(&[0; 6], 0), vec![0; 6]);
    }

    #[test]
    fn one_play_is_one_session_across_restarts() {
        let history = History::default();
        let mut session = history.start("p".into());
        history.0.lock().unwrap().get_mut("p").unwrap().started =
            Some(Instant::now() - Duration::from_secs(200));
        session.observe("victory_gpu::host: 30 fps, 33 ms/frame");
        // The launcher closes it for the F1 menu, and starts it again.
        session.process_ended(
            None,
            true,
            crate::platform::ProcessPeak {
                ram_bytes: Some(3 << 30),
                vram_bytes: Some(11_800 << 20),
            },
        );
        session.restarted();
        history.0.lock().unwrap().get_mut("p").unwrap().started =
            Some(Instant::now() - Duration::from_secs(100));
        session.observe("victory_gpu::host: 50 fps, 20 ms/frame");
        #[cfg(windows)]
        let ok = {
            use std::os::windows::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        #[cfg(unix)]
        let ok = {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        session.process_ended(
            Some(ok),
            false,
            crate::platform::ProcessPeak {
                ram_bytes: Some(5 << 30),
                vram_bytes: None,
            },
        );
        let record = session.finish(Finish {
            stopped_by_player: false,
            through_runner: false,
            record: SessionRecord {
                os: "windows".into(),
                vram: Some(12),
                ..Default::default()
            },
        });
        assert_eq!(record.starts, 2);
        assert_eq!(record.exit, session_record::ExitKind::Ok);
        assert_eq!(record.code, Some(0));
        assert!((299..=301).contains(&record.len), "{}", record.len);
        let fps = record.fps.as_ref().unwrap();
        assert_eq!((fps.n, fps.avg), (2, 40.0));
        assert_eq!(record.tel.as_ref().unwrap().dips, Some(0));
        // The peaks of every start, the larger of each; 11.5 of 12 GB is about the card's limit.
        assert_eq!(
            record.mem,
            session_record::MemPeak {
                ram: Some(5.0),
                vram: Some(11.5),
                vlim: Some(true)
            }
        );
        assert_eq!(record.os, "windows");
        assert_eq!(history.sessions("p"), vec![record.clone()]);
        // The text summary covers the whole Play as well.
        let next = history.start("p".into());
        assert_eq!(history.sessions("p").len(), 1);
        drop(next);
        // Saved with the settings, and only the last ones are kept.
        let saved: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        assert_eq!(saved.sessions("p"), vec![record]);
        for _ in 0..session_record::KEPT + 3 {
            let session = history.start("p".into());
            session.finish(Finish {
                stopped_by_player: true,
                through_runner: false,
                record: SessionRecord::default(),
            });
        }
        let kept = history.sessions("p");
        assert_eq!(kept.len(), session_record::KEPT);
        assert!(kept
            .iter()
            .all(|r| r.exit == session_record::ExitKind::Stopped && r.fps.is_none()));
        assert!(history.sessions("unplayed").is_empty());
    }

    #[test]
    fn a_removed_session_takes_its_readings_out_of_the_average_and_the_history() {
        let history = History::default();
        let play = |at: u64, readings: &[f64]| {
            let mut session = history.start("p".into());
            session.at = at;
            for reading in readings {
                session.observe(&format!("victory_gpu::host: {reading} fps, 16.7 ms/frame"));
            }
            session.finish(Finish {
                stopped_by_player: false,
                through_runner: false,
                record: SessionRecord::default(),
            });
        };
        play(100, &[30.0, 30.0]);
        play(200, &[60.0, 20.0]);
        assert_eq!(history.averages(true)["p"], 35.0);
        assert_eq!(history.averages(false)["p"], 80.0 / 3.0);
        // The shares are saved with the history.
        let saved: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        assert!(saved.delete_session("p", 200));
        assert_eq!(saved.averages(true)["p"], 30.0);
        assert_eq!(saved.averages(false)["p"], 30.0);
        assert_eq!(saved.sessions("p").len(), 1);
        assert!(!saved.delete_session("p", 200), "already gone");
        assert!(!saved.delete_session("other", 100));
        assert!(saved.delete_session("p", 100));
        assert!(saved.averages(true).is_empty() && saved.averages(false).is_empty());
        assert!(saved.sessions("p").is_empty());
        // The original is untouched.
        assert_eq!(history.sessions("p").len(), 2);
    }

    #[test]
    fn removing_a_pre_reset_session_leaves_the_new_readings_alone() {
        let history = History::default();
        let play = |at, readings: &[f64]| {
            let mut session = history.start("p".into());
            session.at = at;
            for &fps in readings {
                session.observe_fps(fps);
            }
            session.finish(Finish {
                stopped_by_player: false,
                through_runner: false,
                record: SessionRecord::default(),
            });
        };
        play(100, &[10.0, 20.0]);
        history.reset_fps("p");
        play(200, &[30.0, 60.0, 30.0]);
        let saved: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        assert!(saved.delete_session("p", 100));
        assert_eq!(saved.averages(true)["p"], 40.0);
        assert_eq!(saved.averages(false)["p"], 30.0);
        assert!(saved.delete_session("p", 200));
        assert!(saved.averages(true).is_empty() && saved.averages(false).is_empty());
    }

    #[test]
    fn removing_a_session_reset_mid_play_only_subtracts_its_new_readings() {
        let history = History::default();
        let mut first = history.start("p".into());
        first.at = 100;
        first.observe_fps(10.0);
        history.reset_fps("p");
        first.observe_fps(20.0);
        let record = first.finish(Finish {
            stopped_by_player: false,
            through_runner: false,
            record: SessionRecord::default(),
        });
        assert_eq!(record.fps.unwrap().n, 2);
        let next = history.start("p".into());
        next.observe_fps(40.0);
        assert!(history.delete_session("p", 100));
        assert_eq!(history.averages(true)["p"], 40.0);
        assert_eq!(history.averages(false)["p"], 40.0);
    }

    #[test]
    fn a_session_from_before_shares_were_kept_comes_out_by_its_readings_after_the_warm_up() {
        let session = |at: u64| {
            format!(
                r#"{{"at":{at},"len":2137,"fps":{{"n":1903,"t0":120,"t1":2137,"avg":24.3,"med":20.1,"p5":10.8,"p1":6.7,"bands":[2,20,29,46,3,0],"iv":1.0}}}}"#
            )
        };
        // 1903 readings after the warm-up and about 120 in it: nothing else is left once it goes.
        let only: History = serde_json::from_str(&format!(
            r#"{{"p":{{"total_ms":1,"session_ms":1,"samples":0,"mean_fps":0,"all_sessions":{{"samples":2023,"mean":22.0}},"without_exact_60":{{"samples":2023,"mean":22.0}},"sessions":[{}]}}}}"#,
            session(5)
        ))
        .unwrap();
        assert!(only.delete_session("p", 5));
        assert!(only.averages(true).is_empty() && only.averages(false).is_empty());
        // With earlier readings from other sessions in the average they stay, re-weighted.
        let more: History = serde_json::from_str(&format!(
            r#"{{"p":{{"total_ms":1,"session_ms":1,"samples":0,"mean_fps":0,"all_sessions":{{"samples":5000,"mean":40.0}},"sessions":[{}]}}}}"#,
            session(5)
        ))
        .unwrap();
        assert!(more.delete_session("p", 5));
        let rest = more.averages(true)["p"];
        assert!(rest > 40.0 && rest < 80.0, "{rest}");
    }

    #[test]
    fn only_finite_renderer_measurements_count() {
        assert_eq!(renderer_fps("target 60 fps, 16.7 ms/frame"), None);
        assert_eq!(renderer_fps("victory_gpu::host: NaN fps, 0 ms/frame"), None);
        assert_eq!(
            renderer_fps("victory_gpu::host: 20 fps, unknown ms/frame"),
            None
        );
        assert_eq!(
            renderer_fps("victory_gpu::host: 0.0 fps, 0.0 ms/frame"),
            Some(0.0)
        );
    }
}
