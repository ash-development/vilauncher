//! Offering to track a game the launcher did not start. A game opened from its own launcher
//! (VODKA's `vodka-launcher.exe`, say) runs without a session, so its frame rate and
//! length are lost unless the player remembers Track a running program. Every few seconds the
//! launcher looks for the installed build's own program among the running ones; when one is
//! there, the window asks "Track it?" once. The answer is the player's: Track starts the same
//! session the Track dialog does, Not now is remembered for that process.
//!
//! Only a game opened from its project's own launcher is offered (the launcher runs from the
//! project's folder), and only the program of the installed build counts: its file name, running from the
//! folder it is installed in. A launcher, or a copy of the game from somewhere else, is left to
//! the Track dialog.

use super::*;
use crate::platform::RunningProgram;
use std::collections::HashSet;
use std::time::Duration;

/// How often the running programs are looked at.
pub(crate) const SCAN_SECONDS: u64 = 5;

/// An installed project's program, as the running ones are compared to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub repo: String,
    /// The program's file name.
    pub name: String,
    /// The folder it is installed in.
    pub dir: PathBuf,
    /// Everything the project installed. Its own launcher runs from here.
    pub root: PathBuf,
}

/// A running program of an installed project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Found {
    pub repo: String,
    pub name: String,
    pub pid: u32,
}

/// The programs of the installed projects among `projects`. A program previously tracked for a
/// build is preferred over `project_exe` as long as it still exists on disk. A project's own
/// launcher is not its game.
pub(crate) fn targets(
    projects: &[Project],
    tracked: &std::collections::BTreeMap<String, PathBuf>,
) -> Vec<Target> {
    projects
        .iter()
        .filter_map(|p| {
            let root = target_dir(&p.repo);
            let exe = saved_program(tracked.get(&project_key(&p.repo)))
                .or_else(|| project_exe(p).ok())?;
            let name = exe.file_name()?.to_string_lossy().into_owned();
            if crate::own_launcher::is_launcher_name(&name) {
                return None;
            }
            Some(Target {
                repo: p.repo.clone(),
                name,
                dir: exe.parent()?.to_path_buf(),
                root,
            })
        })
        .collect()
}

/// The saved program for a build, if it still exists and is not a launcher itself.
fn saved_program(saved: Option<&PathBuf>) -> Option<PathBuf> {
    let path = saved?;
    let name = path.file_name()?.to_str()?;
    if crate::own_launcher::is_launcher_name(name) || !path.is_file() {
        return None;
    }
    Some(path.clone())
}

/// How long the list of what to look for is kept before it is made again (a project installed
/// or removed in the meantime is seen after this).
const TARGETS_KEPT: Duration = Duration::from_secs(60);

/// One scan: what was found, and the ids of every running process (None when nothing was
/// looked for). The running programs are looked at only when there is something to look for.
pub(crate) fn scan(
    targets: &[Target],
    declined: &HashSet<u32>,
) -> (Option<Found>, Option<HashSet<u32>>) {
    if targets.is_empty() {
        return (None, None);
    }
    let programs = crate::platform::running_programs();
    let running = programs.iter().map(|p| p.pid).collect();
    (find(targets, &programs, declined), Some(running))
}

/// The processes said no to that still run: an id is forgotten only once its process ended
/// (a later process may reuse it). Not finding a declined game is not its end: `find` leaves
/// it out on purpose. Nothing looked for: nothing to remember.
fn still_declined(declined: &HashSet<u32>, running: Option<&HashSet<u32>>) -> HashSet<u32> {
    match running {
        Some(running) => declined.intersection(running).copied().collect(),
        None => HashSet::new(),
    }
}

/// The first project whose installed program is running, and one of its processes (the lowest
/// id, the one that started the others). A project with a process the player already said no
/// to is left out whole: its helpers have the same program.
pub(crate) fn find(
    targets: &[Target],
    programs: &[RunningProgram],
    declined: &HashSet<u32>,
) -> Option<Found> {
    let mut sorted: Vec<&RunningProgram> = programs.iter().collect();
    sorted.sort_by_key(|p| p.pid);
    targets.iter().find_map(|target| {
        // Only a game opened from its project's own launcher is offered: a program that runs
        // the game by itself is not what this is for.
        let launched = sorted.iter().any(|p| {
            crate::own_launcher::is_launcher_name(&p.name)
                && p.path
                    .as_deref()
                    .is_some_and(|path| runs_from(path, &target.root))
        });
        if !launched {
            return None;
        }
        let mine: Vec<&&RunningProgram> = sorted
            .iter()
            .filter(|p| {
                p.name.eq_ignore_ascii_case(&target.name)
                    && p.path
                        .as_deref()
                        .is_some_and(|path| runs_from(path, &target.dir))
            })
            .collect();
        if mine.iter().any(|p| declined.contains(&p.pid)) {
            return None;
        }
        mine.first().map(|p| Found {
            repo: target.repo.clone(),
            name: p.name.clone(),
            pid: p.pid,
        })
    })
}

/// What to offer after a scan: the program found, once the scan before saw the same one.
fn offer_for(seen_before: Option<u32>, found: Option<&Found>) -> Option<Found> {
    found.filter(|f| seen_before == Some(f.pid)).cloned()
}

impl App {
    /// What a scan looks for: the installed projects' programs. Quick, so the launcher's lock
    /// is held only for this and for [`App::apply_detection`], not for the scan itself.
    pub(crate) fn detection_targets(&mut self) -> (Vec<Target>, HashSet<u32>) {
        if self.saved.skip_run_detection {
            self.detect_targets = None;
            return (Vec::new(), HashSet::new());
        }
        // Made again at most once a minute: it looks at every listed project's files.
        let list = match &self.detect_targets {
            Some((at, list)) if at.elapsed() < TARGETS_KEPT => list.clone(),
            _ => {
                let list = targets(&self.all_projects(), &self.saved.tracked_programs);
                self.detect_targets = Some((Instant::now(), list.clone()));
                list
            }
        };
        (list, self.declined_runs.clone())
    }

    /// What a scan found. The offer shows once the same program was seen in two scans in a row
    /// (a program that opens and closes at once, such as a launcher's helper, is not offered),
    /// and not while a job runs: Play and Track are their own sessions.
    pub(crate) fn apply_detection(
        &mut self,
        ctx: &Ctx,
        found: Option<Found>,
        running: Option<HashSet<u32>>,
    ) {
        let found = found.filter(|_| !self.job_running().0 && !self.saved.skip_run_detection);
        let offer = offer_for(self.run_candidate, found.as_ref());
        self.run_candidate = found.as_ref().map(|f| f.pid);
        self.declined_runs = still_declined(&self.declined_runs, running.as_ref());
        if offer != self.detected_run {
            self.detected_run = offer;
            ctx.request_repaint();
        }
    }

    /// Not now: the offer for `pid` is not made again while it runs.
    pub(crate) fn decline_detected(&mut self, pid: u32) {
        self.declined_runs.insert(pid);
        if self.detected_run.as_ref().is_some_and(|f| f.pid == pid) {
            self.detected_run = None;
        }
    }

    /// Remembers `program` for build `p` so future scans look for it first. Only a non-launcher
    /// program running from the build's install (or its Play program's folder) is saved.
    pub(crate) fn remember_tracked_program(&mut self, p: &Project, program: &RunningProgram) {
        let Some(path) = program.path.as_deref() else {
            return;
        };
        if crate::own_launcher::is_launcher_name(&program.name) || !is_from_install(p, path) {
            return;
        }
        let key = project_key(&p.repo);
        if self.saved.tracked_programs.get(&key).map(PathBuf::as_path) != Some(path) {
            self.saved.tracked_programs.insert(key, path.to_path_buf());
            self.detect_targets = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(pid: u32, name: &str, dir: &Path) -> RunningProgram {
        RunningProgram {
            pid,
            name: name.into(),
            path: Some(dir.join(name)),
        }
    }

    fn target(dir: &Path) -> Target {
        Target {
            repo: "skuza-oss/vodka".into(),
            name: "vodka.exe".into(),
            dir: dir.to_path_buf(),
            root: dir.to_path_buf(),
        }
    }

    #[test]
    fn the_installed_game_is_found_but_not_its_launcher_or_a_copy_elsewhere() {
        let here = std::env::temp_dir().join("vilauncher-detect-test-a");
        let elsewhere = std::env::temp_dir().join("vilauncher-detect-test-b");
        let targets = [target(&here)];
        let none = HashSet::new();
        assert_eq!(find(&targets, &[], &none), None);
        // The project's own launcher runs from the folder, but is not the game.
        assert_eq!(
            find(&targets, &[program(10, "vodka-launcher.exe", &here)], &none),
            None
        );
        // The same file name from another folder is somebody else's copy.
        assert_eq!(
            find(&targets, &[program(11, "vodka.exe", &elsewhere)], &none),
            None
        );
        // A program with no readable path cannot be told from another.
        let hidden = RunningProgram {
            pid: 12,
            name: "vodka.exe".into(),
            path: None,
        };
        assert_eq!(find(&targets, &[hidden], &none), None);
        // Without the launcher running, the game alone is not offered.
        assert_eq!(
            find(&targets, &[program(30, "vodka.exe", &here)], &none),
            None
        );
        // The game, with its helpers: the lowest id is the one offered.
        let running = [
            program(40, "vodka.exe", &here),
            program(30, "vodka.exe", &here),
            program(20, "vodka-launcher.exe", &here),
        ];
        assert_eq!(
            find(&targets, &running, &none),
            Some(Found {
                repo: "skuza-oss/vodka".into(),
                name: "vodka.exe".into(),
                pid: 30
            })
        );
        // The name is compared as Windows does.
        let both = [
            program(5, "VODKA.EXE", &here),
            program(4, "Vodka-Launcher.exe", &here),
        ];
        assert!(find(&targets, &both, &none).is_some());
    }

    #[test]
    fn not_now_lasts_while_the_declined_process_runs() {
        let declined: HashSet<u32> = [40].into_iter().collect();
        // The game still runs: `find` leaves it out, but the "Not now" stays.
        let running: HashSet<u32> = [7, 40, 41].into_iter().collect();
        assert_eq!(still_declined(&declined, Some(&running)), declined);
        // It ended: its id is forgotten, as a later process may reuse it.
        let running: HashSet<u32> = [7, 41].into_iter().collect();
        assert!(still_declined(&declined, Some(&running)).is_empty());
        // Nothing looked for (setting off, nothing installed): nothing kept.
        assert!(still_declined(&declined, None).is_empty());
    }

    #[test]
    fn a_declined_program_is_not_offered_again_with_its_helpers() {
        let here = std::env::temp_dir().join("vilauncher-detect-test-c");
        let targets = [target(&here)];
        let running = [
            program(20, "vodka-launcher.exe", &here),
            program(30, "vodka.exe", &here),
            program(40, "vodka.exe", &here),
        ];
        // One process said no to: the project is left out while any process of it is declined.
        assert_eq!(
            find(&targets, &running, &HashSet::from([40])),
            None,
            "a project with a declined process is left out whole"
        );
        assert_eq!(find(&targets, &running, &HashSet::from([30])), None);
        assert!(find(&targets, &running, &HashSet::from([99])).is_some());
    }

    #[test]
    fn a_program_is_offered_only_when_two_scans_in_a_row_saw_it() {
        let found = |pid| Found {
            repo: "skuza-oss/vodka".into(),
            name: "vodka.exe".into(),
            pid,
        };
        assert_eq!(offer_for(None, Some(&found(7))), None, "first sighting");
        assert_eq!(offer_for(Some(7), Some(&found(7))), Some(found(7)));
        assert_eq!(
            offer_for(Some(7), Some(&found(8))),
            None,
            "a different process"
        );
        assert_eq!(offer_for(Some(7), None), None, "it closed");
    }

    #[test]
    fn a_launcher_is_not_a_projects_game() {
        assert!(crate::own_launcher::is_launcher_name("vodka-launcher.exe"));
        assert!(!crate::own_launcher::is_launcher_name("vodka.exe"));
    }

    #[test]
    fn a_saved_program_is_preferred_when_it_exists_and_is_not_a_launcher() {
        let dir =
            std::env::temp_dir().join(format!("vilauncher-saved-prog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let game = dir.join("vodka.exe");
        let launcher = dir.join("vodka-launcher.exe");
        let missing = dir.join("gone.exe");
        std::fs::write(&game, b"MZ").unwrap();
        std::fs::write(&launcher, b"MZ").unwrap();

        assert_eq!(saved_program(Some(&game)), Some(game));
        assert_eq!(saved_program(Some(&launcher)), None);
        assert_eq!(saved_program(Some(&missing)), None);
        assert_eq!(saved_program(None), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_tracked_programs_persist_with_defaults() {
        let plain: Saved = serde_json::from_str("{}").unwrap();
        assert!(plain.tracked_programs.is_empty());

        let mut saved = Saved::default();
        saved.tracked_programs.insert(
            "skuza-oss/vodka".into(),
            PathBuf::from("C:/vodka/vodka.exe"),
        );
        let json = serde_json::to_string(&saved).unwrap();
        let back: Saved = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back.tracked_programs.get("skuza-oss/vodka"),
            Some(&PathBuf::from("C:/vodka/vodka.exe"))
        );
    }
}
