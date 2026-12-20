//! The launcher's command line: `VILauncher cli <command> [args] [--json]`, without a window.
//! The read-only commands always run; the changing ones (jobs and `set`) need Developer mode,
//! AI agent access and no other VILauncher window, the same rule `--fix` always had.
//!
//! The old flags stay as aliases (scripts/vilauncher-agent.mjs runs them): `--fix <repo>`,
//! `--dev-run <repo>`, `--runtime-deps [<repo>]` and `--dump-snapshot`.
//!
//! Exit codes: 0 ok, 1 refused, 2 usage, 3 failure. Errors go to stderr. Everything printed
//! is scrubbed of the player's name and folders, as the job log is.

use crate::launcher::{Action, App, Outcome, SaveChoice};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const OK: i32 = 0;
const REFUSED: i32 = 1;
const USAGE: i32 = 2;
const FAILURE: i32 = 3;
/// `harness`: the run went, and its verdict is fail.
const VERDICT_FAIL: i32 = 4;

/// A job the CLI can start for one project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JobKind {
    Install,
    Update,
    Play,
    Fix,
    DevRun,
}

impl JobKind {
    fn word(self) -> &'static str {
        match self {
            JobKind::Install => "install",
            JobKind::Update => "update",
            JobKind::Play => "play",
            JobKind::Fix => "fix",
            JobKind::DevRun => "dev-run",
        }
    }
}

/// The Developer options `set` may change. Developer mode and agent access are not among
/// them: those need the warning in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DevKey {
    KeepLogHistory,
    VerboseBuilds,
    DiagnosticsBuilds,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Cmd {
    Help,
    Version,
    Status,
    Projects {
        installed: bool,
    },
    Project {
        repo: String,
    },
    Logs {
        repo: String,
        tail: Option<usize>,
    },
    Deps {
        repo: Option<String>,
    },
    Snapshot,
    Settings,
    Job {
        kind: JobKind,
        repo: String,
    },
    Set {
        key: DevKey,
        value: bool,
    },
    /// The test harness (harness.rs): one run under a scenario (`boot` when none is named).
    Harness {
        repo: String,
        scenario: Option<String>,
        minutes: Option<u32>,
    },
    HarnessList {
        repo: String,
    },
    HarnessResults {
        repo: String,
        last: Option<usize>,
    },
    /// What Add a build › Find builds on this PC sees in a folder.
    Find {
        folder: String,
    },
    /// Takes one found build in where it is (find_actions.rs `adopt_builds`).
    Adopt {
        folder: String,
        repo: String,
    },
    /// The Multiplayer tab (multiplayer.rs `view`), summed up.
    Mp,
    MpServers {
        again: bool,
    },
    MpChecks {
        build: Option<String>,
    },
    /// The build to play online with (`mp_setup_build`).
    MpBuild {
        repo: String,
    },
    MpInstall {
        id: String,
    },
    /// The hosting check's firewall fix: the server's inbound allow rules narrowed to home
    /// networks, the launcher's own home-only rule added (one Windows prompt).
    MpFirewall {
        id: String,
    },
    /// The project's server, in the foreground for `minutes`, then stopped.
    MpHost {
        id: String,
        minutes: u32,
    },
    /// The Join sheet's flow; `dry_run`: its checks and the commands it would run, only.
    MpJoin {
        id: String,
        address: String,
        build: Option<String>,
        dry_run: bool,
    },
}

impl Cmd {
    /// Whether the command changes anything (and so needs Developer mode and agent access).
    fn changes(&self) -> bool {
        matches!(
            self,
            Cmd::Job { .. }
                | Cmd::Set { .. }
                | Cmd::Harness { .. }
                | Cmd::Adopt { .. }
                | Cmd::MpBuild { .. }
                | Cmd::MpInstall { .. }
                | Cmd::MpFirewall { .. }
                | Cmd::MpHost { .. }
                | Cmd::MpJoin { dry_run: false, .. }
        )
    }

    /// Whether the command is the test harness's, which needs it on.
    fn harness(&self) -> bool {
        matches!(
            self,
            Cmd::Harness { .. } | Cmd::HarnessList { .. } | Cmd::HarnessResults { .. }
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Parsed {
    pub(crate) cmd: Cmd,
    pub(crate) json: bool,
}

/// Why a command line was not understood (exit 2), or a refusal (exit 1).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ParseError {
    Usage(String),
    Refused(String),
}

const HELP: &str = "\
Usage: VILauncher cli <command> [arguments] [--json]

Read-only, always allowed:
  help                          this list
  version                       the launcher's version
  status                        version, Developer mode, agent access, workspace kind, job, projects
  projects [--installed]        repo, name, installed, version, kind
  project <repo>                one project as the window sees it
  logs <repo> [--tail N]        the last job's log (logs/<slug>.log)
  deps [<repo>]                 what builds need on this PC, and a build's libraries
  snapshot                      the launcher's whole state, as JSON
  settings                      the Developer settings
  harness-list <repo>           the test harness scenarios a project can run (harness on)
  harness-results <repo> [--last N]
                                the newest test harness verdicts (harness on)
  find <folder>                 the builds Find builds on this PC sees there: repo, kind, program
  mp                            the Multiplayer tab: projects, how, installed, latest, builds,
                                hosting, clashes
  mp servers [--again]          the server lists: counts per list, then each server
                                (--again: read the lists now, not the last minute's)
  mp checks [--build <repo>]    the online setup checks for that build (or the chosen one)
  mp join <project> <host:port> --dry-run [--build <repo>]
                                the Join checks and the commands a join would run; nothing runs

Changing (Developer mode and AI agent access on, no VILauncher window running):
  install <repo>                install a project
  update <repo>                 update an installed project
  play <repo>                   play, continuing the build's saves
  fix <repo>                    Fix and verify
  dev-run <repo>                one developer run, output kept in logs/devrun/
  set <option> <true|false>     keep_log_history, verbose_builds or diagnostics_builds
  harness <repo> [--scenario X] [--minutes N]
                                one test harness run (boot by default), its verdict in
                                logs/harness/; the harness must be on. Exit 0 pass, 4 fail, 3 error
  These need --yes (without it: exit 1 and what they would do):
  adopt <folder> --repo <owner/name> --yes
                                take the build of that project found in the folder in where it
                                is (a link or the program's path; nothing is moved or deleted)
  mp build <repo> --yes         the build to play online with
  mp firewall <id> --yes        let its server in on home networks only (one Windows prompt)
  mp install <project> --yes    install or update the project's client, with its progress
  mp host <project> [--minutes N] --yes
                                start the project's server (its download first when missing),
                                print its log as it comes; stopped after N minutes (60), when it
                                exits, or on Ctrl-C
  mp join <project> <host:port> [--build <repo>] --yes
                                the Join flow: checks, client install, start; then waits for the
                                game and prints the problem it had or done. Exit 0 done, 3 failed.
                                The game keeps running if this ends early.

Jobs print their log as it comes and end with a STAGE line.
--json prints one JSON object at the end instead.
Exit codes: 0 ok, 1 refused, 2 usage error, 3 failure. Errors go to stderr.";

/// The arguments after `cli`.
pub(crate) fn parse(args: &[String]) -> Result<Parsed, ParseError> {
    let usage = |text: String| Err(ParseError::Usage(text));
    let mut json = false;
    let mut installed = false;
    let mut tail = None;
    let mut scenario: Option<String> = None;
    let mut minutes = None;
    let mut last = None;
    let mut repo_flag: Option<String> = None;
    let mut build: Option<String> = None;
    let mut again = false;
    let mut yes = false;
    let mut dry_run = false;
    let mut words: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--json" => json = true,
            "--installed" => installed = true,
            "--tail" => {
                let Some(n) = args.get(i + 1).and_then(|n| n.parse::<usize>().ok()) else {
                    return usage("--tail needs a number".into());
                };
                tail = Some(n);
                i += 1;
            }
            "--scenario" => {
                let Some(name) = args.get(i + 1).filter(|n| !n.starts_with('-')) else {
                    return usage("--scenario needs a name".into());
                };
                scenario = Some(name.clone());
                i += 1;
            }
            "--minutes" | "--last" => {
                let Some(n) = args
                    .get(i + 1)
                    .and_then(|n| n.parse::<u32>().ok())
                    .filter(|n| *n > 0)
                else {
                    return usage(format!("{arg} needs a number"));
                };
                if arg == "--minutes" {
                    minutes = Some(n);
                } else {
                    last = Some(n as usize);
                }
                i += 1;
            }
            "--again" => again = true,
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--repo" | "--build" => {
                let Some(value) = args.get(i + 1).filter(|n| !n.starts_with('-')) else {
                    return usage(format!("{arg} needs a repo (owner/name)"));
                };
                if arg == "--repo" {
                    repo_flag = Some(value.clone());
                } else {
                    build = Some(value.clone());
                }
                i += 1;
            }
            "--help" | "-h" => words.insert(0, "help"),
            a if a.starts_with("--") => return usage(format!("unknown option {a}")),
            a => words.push(a),
        }
        i += 1;
    }
    let (name, rest) = match words.split_first() {
        Some((name, rest)) => (*name, rest),
        None => ("help", &[][..]),
    };
    let count = |allowed: &[usize]| -> Result<(), ParseError> {
        if allowed.contains(&rest.len()) {
            Ok(())
        } else {
            Err(ParseError::Usage(format!(
                "{name} takes {} argument(s). Run: VILauncher cli help",
                allowed
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(" or ")
            )))
        }
    };
    let repo = || rest[0].to_string();
    // `mp <sub>`: the subcommand decides the flags.
    let sub = if name == "mp" {
        rest.first().copied().unwrap_or("")
    } else {
        ""
    };
    let is = |n: &str, s: &str| name == n && sub == s;
    if minutes.is_some() && name != "harness" && !is("mp", "host") {
        return usage(format!("{name} does not take --minutes"));
    }
    if repo_flag.is_some() && name != "adopt" {
        return usage(format!("{name} does not take --repo"));
    }
    if build.is_some() && !is("mp", "checks") && !is("mp", "join") {
        return usage(format!("{name} does not take --build"));
    }
    if again && !is("mp", "servers") {
        return usage(format!("{name} does not take --again"));
    }
    if dry_run && !is("mp", "join") {
        return usage(format!("{name} does not take --dry-run"));
    }
    let changing_word = name == "adopt"
        || (name == "mp" && ["build", "install", "firewall", "host", "join"].contains(&sub));
    if yes && !changing_word {
        return usage(format!("{name} does not take --yes"));
    }
    if installed && name != "projects" {
        return usage(format!("{name} does not take --installed"));
    }
    if tail.is_some() && name != "logs" {
        return usage(format!("{name} does not take --tail"));
    }
    if scenario.is_some() && name != "harness" {
        return usage(format!("{name} does not take --scenario or --minutes"));
    }
    if last.is_some() && name != "harness-results" {
        return usage(format!("{name} does not take --last"));
    }
    let cmd = match name {
        "help" => {
            count(&[0])?;
            Cmd::Help
        }
        "version" => {
            count(&[0])?;
            Cmd::Version
        }
        "status" => {
            count(&[0])?;
            Cmd::Status
        }
        "projects" => {
            count(&[0])?;
            Cmd::Projects { installed }
        }
        "project" => {
            count(&[1])?;
            Cmd::Project { repo: repo() }
        }
        "logs" => {
            count(&[1])?;
            Cmd::Logs { repo: repo(), tail }
        }
        "deps" => {
            count(&[0, 1])?;
            Cmd::Deps {
                repo: rest.first().map(|r| r.to_string()),
            }
        }
        "snapshot" => {
            count(&[0])?;
            Cmd::Snapshot
        }
        "settings" => {
            count(&[0])?;
            Cmd::Settings
        }
        "install" | "update" | "play" | "fix" | "dev-run" => {
            count(&[1])?;
            let kind = match name {
                "install" => JobKind::Install,
                "update" => JobKind::Update,
                "play" => JobKind::Play,
                "fix" => JobKind::Fix,
                _ => JobKind::DevRun,
            };
            Cmd::Job { kind, repo: repo() }
        }
        "set" => {
            count(&[2])?;
            let key = match rest[0] {
                "keep_log_history" => DevKey::KeepLogHistory,
                "verbose_builds" => DevKey::VerboseBuilds,
                "diagnostics_builds" => DevKey::DiagnosticsBuilds,
                "developer_mode" | "agent_access" => {
                    return Err(ParseError::Refused(format!(
                        "{} can only be changed in the window, after its warning.",
                        rest[0]
                    )))
                }
                other => {
                    return usage(format!(
                        "unknown option {other}: keep_log_history, verbose_builds or diagnostics_builds"
                    ))
                }
            };
            let value = match rest[1] {
                "true" | "on" => true,
                "false" | "off" => false,
                other => return usage(format!("{other} is not true or false")),
            };
            Cmd::Set { key, value }
        }
        "harness" => {
            count(&[1])?;
            Cmd::Harness {
                repo: repo(),
                scenario,
                minutes,
            }
        }
        "harness-list" => {
            count(&[1])?;
            Cmd::HarnessList { repo: repo() }
        }
        "harness-results" => {
            count(&[1])?;
            Cmd::HarnessResults { repo: repo(), last }
        }
        "find" => {
            count(&[1])?;
            Cmd::Find { folder: repo() }
        }
        "adopt" => {
            count(&[1])?;
            let Some(project) = repo_flag else {
                return usage("adopt needs --repo <owner/name>: the project the build is".into());
            };
            let folder = repo();
            if !yes {
                return Err(ParseError::Refused(format!(
                    "adopt would take the build of {project} found in {folder} in where it is (a folder link, or the program's path; nothing is moved or deleted) and save the settings. Add --yes to do it."
                )));
            }
            Cmd::Adopt {
                folder,
                repo: project,
            }
        }
        "mp" => parse_mp(
            &rest[rest.len().min(1)..],
            sub,
            build,
            again,
            minutes,
            yes,
            dry_run,
        )?,
        other => {
            return usage(format!(
                "unknown command \"{other}\". Run: VILauncher cli help"
            ))
        }
    };
    Ok(Parsed { cmd, json })
}

/// `mp [servers|checks|build|install|host|join] ...`, the words after `mp <sub>` in `rest`.
fn parse_mp(
    rest: &[&str],
    sub: &str,
    build: Option<String>,
    again: bool,
    minutes: Option<u32>,
    yes: bool,
    dry_run: bool,
) -> Result<Cmd, ParseError> {
    let usage = |text: String| Err(ParseError::Usage(text));
    let count = |n: usize| -> Result<(), ParseError> {
        if rest.len() == n {
            Ok(())
        } else {
            Err(ParseError::Usage(format!(
                "mp {sub} takes {n} argument(s). Run: VILauncher cli help"
            )))
        }
    };
    let project = |id: &str| -> Result<String, ParseError> {
        crate::multiplayer::entry(id)
            .map(|e| e.id.clone())
            .map_err(|_| {
                ParseError::Usage(format!(
                    "no multiplayer project {id}: the ids are in VILauncher cli mp"
                ))
            })
    };
    let refuse = |plan: String| Err(ParseError::Refused(format!("{plan} Add --yes to do it.")));
    Ok(match sub {
        "" => Cmd::Mp,
        "servers" => {
            count(0)?;
            Cmd::MpServers { again }
        }
        "checks" => {
            count(0)?;
            Cmd::MpChecks { build }
        }
        "build" => {
            count(1)?;
            let repo = rest[0].to_string();
            if !yes {
                return refuse(format!(
                    "mp build would make {repo} the build to play online with and save the settings."
                ));
            }
            Cmd::MpBuild { repo }
        }
        "firewall" => {
            count(1)?;
            let id = project(rest[0])?;
            if !yes {
                return refuse(format!(
                    "mp firewall would ask Windows (one administrator prompt) to let {id}'s server in on home networks only: its inbound allow rules are set to Private, and the launcher's own rule is added when missing."
                ));
            }
            Cmd::MpFirewall { id }
        }
        "install" => {
            count(1)?;
            let id = project(rest[0])?;
            if !yes {
                return refuse(format!(
                    "mp install would download {id}'s client from its GitHub release and install it (or update it)."
                ));
            }
            Cmd::MpInstall { id }
        }
        "host" => {
            count(1)?;
            let id = project(rest[0])?;
            let minutes = minutes.unwrap_or(60);
            if !yes {
                return refuse(format!(
                    "mp host would download {id}'s server when it is missing, start it on this PC and keep it running for {minutes} minute(s) (or until it exits or Ctrl-C), then stop it."
                ));
            }
            Cmd::MpHost { id, minutes }
        }
        "join" => {
            count(2)?;
            let id = project(rest[0])?;
            let Some((host, port)) = crate::multiplayer::split_address(rest[1]) else {
                return usage(format!("{} is not a server address (host:port)", rest[1]));
            };
            if !yes && !dry_run {
                return refuse(format!(
                    "mp join would run {id}'s Join flow for {host}:{port}: the checks, the client's download and install into the build when needed, then the game. Add --dry-run to see the checks and commands only."
                ));
            }
            Cmd::MpJoin {
                id,
                address: format!("{host}:{port}"),
                build,
                dry_run,
            }
        }
        other => {
            return usage(format!(
                "unknown command \"mp {other}\". Run: VILauncher cli help"
            ))
        }
    })
}

/// The process's arguments as a CLI run: `cli ...`, or one of the old flags. None: the window.
pub(crate) fn from_process_args(args: &[String]) -> Option<Result<Parsed, ParseError>> {
    if args.get(1).map(String::as_str) == Some("cli") {
        return Some(parse(&args[2..]));
    }
    let at = |flag: &str| args.iter().position(|a| a == flag);
    let next = |at: usize| args.get(at + 1).filter(|a| !a.starts_with("--")).cloned();
    for (flag, kind) in [("--fix", JobKind::Fix), ("--dev-run", JobKind::DevRun)] {
        if let Some(at) = at(flag) {
            return Some(match next(at) {
                Some(repo) => Ok(Parsed {
                    cmd: Cmd::Job { kind, repo },
                    json: false,
                }),
                None => Err(ParseError::Usage(format!("{flag} needs a repo"))),
            });
        }
    }
    // The agent tool reads the report as JSON.
    if let Some(at) = at("--runtime-deps") {
        return Some(Ok(Parsed {
            cmd: Cmd::Deps { repo: next(at) },
            json: true,
        }));
    }
    if at("--dump-snapshot").is_some() {
        return Some(Ok(Parsed {
            cmd: Cmd::Snapshot,
            json: false,
        }));
    }
    None
}

/// Whether a changing command may run, from settings.json as read and whether another
/// VILauncher runs: Developer mode on, AI agent access on, and no window.
pub(crate) fn change_allowed(settings: &Value, other_running: bool) -> Result<(), String> {
    let on = |key: &str| settings.get(key) == Some(&Value::Bool(true));
    // Agent access from before Developer mode existed counts as Developer mode (Saved::developer).
    if !on("developer_mode") && !on("agent_access") {
        return Err("Developer mode is off. Ask the player to turn on Developer mode and 'AI agent access' in VILauncher Settings. Nothing was changed.".into());
    }
    if !on("agent_access") {
        return Err("AI agent access is off. Ask the player to turn on 'AI agent access' in VILauncher Settings. Nothing was changed.".into());
    }
    if other_running {
        return Err(
            "VILauncher is running. Close it first: it may hold the files, and it would overwrite the settings."
                .into(),
        );
    }
    Ok(())
}

/// Whether a job may start for this project as the snapshot shows it, before asking the launcher.
pub(crate) fn job_precheck(
    kind: JobKind,
    project: &Value,
    trusted: &[String],
) -> Result<(), String> {
    let installed = project["installed"] == Value::Bool(true);
    let repo = project["repo"].as_str().unwrap_or_default();
    match kind {
        JobKind::Install if installed => Err(format!(
            "{repo} is installed already. To get its newest version: update {repo}"
        )),
        JobKind::Install => {
            // The window asks once before a listed Git project's first install (trust-dialog.tsx).
            let custom = project["custom"] == Value::Bool(true);
            let git = project["kind"] == "git";
            if git && !custom && !trusted.iter().any(|t| t == repo) {
                Err(format!("{repo} was never trusted on this PC. Install it once in the window, which asks whether you trust its author."))
            } else {
                Ok(())
            }
        }
        _ if !installed => Err(format!("{repo} is not installed.")),
        JobKind::Play | JobKind::DevRun if project["runnable"] == Value::Bool(false) => {
            Err(format!("{repo} has no program to start."))
        }
        _ => Ok(()),
    }
}

/// What Play answered: start the game with the build's saves, the game started already, or a
/// refusal when the window has to ask once.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PlayNext {
    Started,
    Saves,
    Refuse(String),
}

pub(crate) fn play_next(answer: &Value) -> PlayNext {
    match answer["next"].as_str() {
        Some("started") => PlayNext::Started,
        Some("saves") => PlayNext::Saves,
        Some("presets") => PlayNext::Refuse(
            "This project asks which launch preset to use. Pick it in the window once, then play from here.".into(),
        ),
        _ => PlayNext::Refuse("Play asked something the command line cannot answer. Play it in the window once.".into()),
    }
}

/// Command shims for the agent kit: `vilauncher` runs the launcher's `cli` with its arguments.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn shims(exe: &Path) -> Vec<(&'static str, String)> {
    let exe = exe.display().to_string();
    if cfg!(windows) {
        // A batch file waits for the (GUI-subsystem) launcher and passes its exit code on.
        vec![(
            "vilauncher.cmd",
            format!("@echo off\r\n\"{exe}\" cli %*\r\nexit /b %ERRORLEVEL%\r\n"),
        )]
    } else {
        let quoted = format!("'{}'", exe.replace('\'', r"'\''"));
        vec![(
            "vilauncher",
            format!("#!/bin/sh\nexec {quoted} cli \"$@\"\n"),
        )]
    }
}

/// Runs a CLI command when the process was started as one, then exits. Returns when the
/// window should start.
pub(crate) fn run_if_asked() {
    let args: Vec<String> = std::env::args().collect();
    let Some(parsed) = from_process_args(&args) else {
        return;
    };
    crate::platform::attach_console();
    let json = args.iter().any(|a| a == "--json") || matches!(&parsed, Ok(p) if p.json);
    let code = match parsed {
        Ok(parsed) => run(parsed),
        Err(ParseError::Usage(text)) => fail(USAGE, &text, json),
        Err(ParseError::Refused(text)) => fail(REFUSED, &text, json),
    };
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

fn fail(code: i32, text: &str, json: bool) -> i32 {
    let kind = match code {
        USAGE => "usage",
        REFUSED => "refused",
        _ => "error",
    };
    if json {
        eprintln!("{}", json!({ "ok": false, "kind": kind, "error": text }));
    } else {
        eprintln!("{kind}: {text}");
    }
    code
}

/// Streamer mode is on for this `mp` command: addresses and folders are printed as `•••`.
static MASK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// [`crate::report::scrub`], and in streamer mode (`mp` commands) addresses and folders masked.
fn scrub_out(text: &str, private: &[String]) -> String {
    let text = crate::report::scrub(text, private);
    if MASK.load(std::sync::atomic::Ordering::Relaxed) {
        crate::multiplayer::privacy::mask(&text)
    } else {
        text
    }
}

/// Scrubs every string in a JSON value of the player's name and folders.
fn scrub_value(value: &mut Value, private: &[String]) {
    match value {
        Value::String(s) => *s = scrub_out(s, private),
        Value::Array(items) => items.iter_mut().for_each(|v| scrub_value(v, private)),
        Value::Object(map) => map.values_mut().for_each(|v| scrub_value(v, private)),
        _ => {}
    }
}

/// Prints the result: the JSON object, or the human lines. Both scrubbed.
fn out(json: bool, mut data: Value, lines: Vec<String>, private: &[String]) {
    if json {
        scrub_value(&mut data, private);
        println!(
            "{}",
            serde_json::to_string_pretty(&data).unwrap_or_default()
        );
    } else {
        for line in lines {
            println!("{}", scrub_out(&line, private));
        }
    }
}

fn new_app() -> App {
    App::new(
        crate::notify::Ctx::new(|| {}),
        crate::settings_store::load(),
    )
}

fn settings_json() -> Value {
    std::fs::read_to_string(crate::settings_store::file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

/// A snapshot once the project list arrived (or after 20 s); with `system`, also the PC's look.
fn wait_snapshot(app: &mut App, system: bool) -> Value {
    let mut snapshot = Value::Null;
    for tries in 0..80 {
        let ready = app.list_ready();
        snapshot = serde_json::to_value(app.snapshot()).unwrap_or(Value::Null);
        if ready && !system {
            break;
        }
        if snapshot["list"]["status"] != "loading"
            && (!system || !snapshot["system"].is_null() || tries >= 76)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    snapshot
}

/// Every project the snapshot knows: the list's and the player's own.
fn all_projects(snapshot: &Value) -> Vec<&Value> {
    let list = snapshot["list"]["items"].as_array().into_iter().flatten();
    let custom = snapshot["custom"].as_array().into_iter().flatten();
    list.chain(custom).collect()
}

fn find_project<'a>(snapshot: &'a Value, repo: &str) -> Option<&'a Value> {
    let all = all_projects(snapshot);
    all.iter()
        .find(|p| p["repo"] == repo)
        .or_else(|| {
            all.iter().find(|p| {
                p["repo"]
                    .as_str()
                    .is_some_and(|r| r.eq_ignore_ascii_case(repo))
            })
        })
        .copied()
}

fn version_of(project: &Value) -> Option<String> {
    if let Some(tag) = project["release"]["tag"].as_str() {
        return Some(tag.to_string());
    }
    project["built"]
        .as_str()
        .map(|c| c.chars().take(10).collect())
}

fn on(settings: &Value, key: &str) -> bool {
    settings.get(key) == Some(&Value::Bool(true))
}

/// A file named after this process's id in `<temp>/vilauncher-cli`, there while the command runs.
/// A window never makes one. A stale file (a crash) only matters if the system gives its id to a
/// new VILauncher window, which then isn't counted: `others` drops files older than two days.
struct CliMark(Option<std::path::PathBuf>);

impl CliMark {
    fn dir() -> std::path::PathBuf {
        std::env::temp_dir().join("vilauncher-cli")
    }

    fn new() -> Self {
        let dir = Self::dir();
        let path = dir.join(std::process::id().to_string());
        let made = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, b""));
        CliMark(made.ok().map(|_| path))
    }

    /// The other command-line runs' process ids.
    fn others() -> Vec<u32> {
        let me = std::process::id();
        let Ok(entries) = std::fs::read_dir(Self::dir()) else {
            return Vec::new();
        };
        let old = std::time::Duration::from_secs(2 * 24 * 3600);
        entries
            .flatten()
            .filter_map(|entry| {
                let fresh = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age < old);
                if !fresh {
                    let _ = std::fs::remove_file(entry.path());
                    return None;
                }
                entry.file_name().to_str()?.parse::<u32>().ok()
            })
            .filter(|pid| *pid != me)
            .collect()
    }
}

impl Drop for CliMark {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn run(parsed: Parsed) -> i32 {
    let json = parsed.json;
    if parsed.cmd.harness() && !on(&settings_json(), "harness_on") {
        return fail(
            REFUSED,
            "The test harness is off. Ask the player to turn on Settings > Developer > Test harness in VILauncher. Nothing was run.",
            json,
        );
    }
    // Marks this process as a command-line run while it lasts, so that another command
    // (`mp join` while `mp host` runs) does not take it for a window.
    let _mark = CliMark::new();
    if parsed.cmd.changes() {
        let skip = CliMark::others();
        let other = match crate::platform::other_launcher_running(std::process::id(), &skip) {
            Ok(other) => other,
            Err(error) => return fail(FAILURE, &error, json),
        };
        if let Err(reason) = change_allowed(&settings_json(), other) {
            return fail(REFUSED, &reason, json);
        }
    }
    match parsed.cmd {
        Cmd::Help => {
            if json {
                println!(
                    "{}",
                    json!({ "ok": true, "help": HELP.lines().collect::<Vec<_>>() })
                );
            } else {
                println!("{HELP}");
            }
            OK
        }
        Cmd::Version => {
            let version = env!("CARGO_PKG_VERSION");
            out(
                json,
                json!({ "ok": true, "version": version }),
                vec![format!("VILauncher {version}")],
                &[],
            );
            OK
        }
        Cmd::Settings => {
            let s = settings_json();
            let developer = on(&s, "developer_mode") || on(&s, "agent_access");
            let data = json!({
                "ok": true,
                "developer_mode": developer,
                "agent_access": on(&s, "agent_access"),
                "keep_log_history": on(&s, "keep_log_history"),
                "verbose_builds": on(&s, "verbose_builds"),
                "diagnostics_builds": on(&s, "diagnostics_builds"),
            });
            let lines = data
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| *k != "ok")
                .map(|(k, v)| format!("{k:<20} {v}"))
                .collect();
            out(json, data, lines, &[]);
            OK
        }
        cmd => with_app(cmd, json),
    }
}

/// The commands that need the launcher itself.
fn with_app(cmd: Cmd, json: bool) -> i32 {
    let mut app = new_app();
    let private = app.private_text();
    if is_mp(&cmd) && app.mp_streamer() {
        MASK.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    match cmd {
        Cmd::Status => {
            let s = settings_json();
            let snap = wait_snapshot(&mut app, false);
            let projects = all_projects(&snap);
            let installed = projects.iter().filter(|p| p["installed"] == true).count();
            let (running, stage) = app.job_running();
            let job = json!({
                "running": running,
                "repo": snap["job"]["repo"],
                "stage": stage,
                "failed": snap["job"]["failed"],
                "active_builds": snap["active_builds"],
            });
            let workspace = if snap["settings"]["install_dir_custom"] == true {
                "custom"
            } else {
                "default"
            };
            let data = json!({
                "ok": true,
                "version": env!("CARGO_PKG_VERSION"),
                "developer_mode": on(&s, "developer_mode") || on(&s, "agent_access"),
                "agent_access": on(&s, "agent_access"),
                "workspace": workspace,
                "list": snap["list"]["status"],
                "job": job,
                "projects": projects.len(),
                "installed": installed,
            });
            let lines = vec![
                format!(
                    "VILauncher {}",
                    data["version"].as_str().unwrap_or_default()
                ),
                format!(
                    "Developer mode:  {}",
                    yes_no(data["developer_mode"] == true)
                ),
                format!("Agent access:    {}", yes_no(data["agent_access"] == true)),
                format!(
                    "Workspace:       {}",
                    data["workspace"].as_str().unwrap_or_default()
                ),
                format!(
                    "Job:             {}",
                    if running {
                        format!(
                            "{} ({})",
                            stage,
                            snap["job"]["repo"].as_str().unwrap_or("a build")
                        )
                    } else {
                        "none running".into()
                    }
                ),
                format!(
                    "Projects:        {} ({} installed, list {})",
                    projects.len(),
                    installed,
                    data["list"].as_str().unwrap_or("unknown")
                ),
            ];
            out(json, data, lines, &private);
            OK
        }
        Cmd::Projects { installed } => {
            let snap = wait_snapshot(&mut app, false);
            let rows: Vec<Value> = all_projects(&snap)
                .into_iter()
                .filter(|p| !installed || p["installed"] == true)
                .map(|p| {
                    json!({
                        "repo": p["repo"],
                        "name": p["name"],
                        "installed": p["installed"],
                        "version": version_of(p),
                        "kind": p["kind"],
                    })
                })
                .collect();
            let lines = rows
                .iter()
                .map(|r| {
                    format!(
                        "{:<44} {:<5} {:<12} {:<6} {}",
                        r["repo"].as_str().unwrap_or_default(),
                        if r["installed"] == true { "yes" } else { "no" },
                        r["version"].as_str().unwrap_or("-"),
                        r["kind"].as_str().unwrap_or_default(),
                        r["name"].as_str().unwrap_or_default(),
                    )
                })
                .collect();
            out(
                json,
                json!({ "ok": true, "projects": rows }),
                lines,
                &private,
            );
            OK
        }
        Cmd::Project { repo } => {
            let snap = wait_snapshot(&mut app, false);
            let Some(project) = find_project(&snap, &repo) else {
                return fail(FAILURE, &format!("no project {repo} in the list"), json);
            };
            let mut data = json!({ "ok": true, "project": project });
            scrub_value(&mut data, &private);
            if json {
                out(json, data, Vec::new(), &private);
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&data["project"]).unwrap_or_default()
                );
            }
            OK
        }
        Cmd::Logs { repo, tail } => {
            let lines = crate::job_log::read_tail(
                &crate::launcher::workspace(),
                &crate::launcher::slug(&repo),
                tail.unwrap_or(usize::MAX),
            );
            match lines {
                Some(lines) => {
                    out(
                        json,
                        json!({ "ok": true, "repo": repo, "lines": lines }),
                        lines.clone(),
                        &private,
                    );
                    OK
                }
                None => {
                    out(
                        json,
                        json!({ "ok": true, "repo": repo, "lines": null }),
                        vec![format!("No job log for {repo} yet.")],
                        &private,
                    );
                    OK
                }
            }
        }
        Cmd::Deps { repo } => {
            if repo.is_some() {
                wait_snapshot(&mut app, false);
            }
            match app.act(Action::RuntimeDeps { repo }) {
                Ok(Outcome::Value(mut report)) => {
                    if let Value::Object(map) = &mut report {
                        map.insert("ok".into(), Value::Bool(true));
                    }
                    let lines = deps_lines(&report);
                    out(json, report, lines, &private);
                    OK
                }
                Ok(_) => OK,
                Err(error) => fail(FAILURE, &crate::report::scrub(&error, &private), json),
            }
        }
        Cmd::Snapshot => {
            let mut snap = wait_snapshot(&mut app, true);
            if snap["list"]["status"] == "loading" {
                return fail(FAILURE, "the project list did not arrive in 20 s", json);
            }
            scrub_value(&mut snap, &private);
            println!(
                "{}",
                serde_json::to_string_pretty(&snap).unwrap_or_default()
            );
            OK
        }
        Cmd::Set { key, value } => {
            let (keep, verbose, diag) = match key {
                DevKey::KeepLogHistory => (Some(value), None, None),
                DevKey::VerboseBuilds => (None, Some(value), None),
                DevKey::DiagnosticsBuilds => (None, None, Some(value)),
            };
            if let Err(error) = app.act(Action::SetDeveloper {
                developer_mode: None,
                keep_log_history: keep,
                verbose_builds: verbose,
                diagnostics_builds: diag,
            }) {
                return fail(FAILURE, &error, json);
            }
            crate::settings_store::save(&app.saved, &mut String::new());
            let name = match key {
                DevKey::KeepLogHistory => "keep_log_history",
                DevKey::VerboseBuilds => "verbose_builds",
                DevKey::DiagnosticsBuilds => "diagnostics_builds",
            };
            let mut data = json!({ "ok": true });
            data[name] = Value::Bool(value);
            out(
                json,
                data,
                vec![format!("{name} is now {value}.")],
                &private,
            );
            OK
        }
        Cmd::Job { kind, repo } => run_job(&mut app, kind, &repo, json, &private),
        Cmd::Harness {
            repo,
            scenario,
            minutes,
        } => run_harness(&mut app, &repo, scenario, minutes, json, &private),
        Cmd::HarnessList { repo } => {
            wait_snapshot(&mut app, false);
            match app.act(Action::HarnessScenarios { repo: repo.clone() }) {
                Ok(Outcome::Value(mut found)) => {
                    let mut lines = vec![format!("Test harness scenarios for {repo}:")];
                    for s in found["scenarios"].as_array().into_iter().flatten() {
                        lines.push(format!(
                            "  {:<16} {:<9} {:>6} s  {}",
                            s["name"].as_str().unwrap_or_default(),
                            s["source"].as_str().unwrap_or_default(),
                            s["timeout_s"],
                            s["description"].as_str().unwrap_or_default()
                        ));
                    }
                    for problem in found["problems"].as_array().into_iter().flatten() {
                        lines.push(format!("Skipped: {}", problem.as_str().unwrap_or_default()));
                    }
                    found["ok"] = Value::Bool(true);
                    found["repo"] = Value::String(repo);
                    out(json, found, lines, &private);
                    OK
                }
                Ok(_) => OK,
                Err(error) => fail(FAILURE, &crate::report::scrub(&error, &private), json),
            }
        }
        Cmd::HarnessResults { repo, last } => {
            wait_snapshot(&mut app, false);
            match app.act(Action::HarnessResults {
                repo: Some(repo.clone()),
                last: Some(last.unwrap_or(10)),
            }) {
                Ok(Outcome::Value(list)) => {
                    let items = list.as_array().cloned().unwrap_or_default();
                    let mut lines = vec![if items.is_empty() {
                        format!("No test harness verdicts for {repo} yet.")
                    } else {
                        format!("Test harness verdicts for {repo} (newest first):")
                    }];
                    for v in &items {
                        lines.push(format!(
                            "  {:<5} {:<16} {:>7} s  {}",
                            v["result"].as_str().unwrap_or_default().to_uppercase(),
                            v["scenario"].as_str().unwrap_or_default(),
                            v["duration_s"],
                            v["file"].as_str().unwrap_or_default()
                        ));
                    }
                    out(
                        json,
                        json!({ "ok": true, "repo": repo, "verdicts": items }),
                        lines,
                        &private,
                    );
                    OK
                }
                Ok(_) => OK,
                Err(error) => fail(FAILURE, &crate::report::scrub(&error, &private), json),
            }
        }
        Cmd::Find { folder } => run_find(&mut app, &folder, json, &private),
        Cmd::Adopt { folder, repo } => run_adopt(&mut app, &folder, &repo, json, &private),
        Cmd::Mp => run_mp_view(&mut app, json, &private),
        Cmd::MpServers { again } => run_mp_servers(&mut app, again, json, &private),
        Cmd::MpChecks { build } => run_mp_checks(&mut app, build, json, &private),
        Cmd::MpBuild { repo } => run_mp_build(&mut app, &repo, json, &private),
        Cmd::MpInstall { id } => run_mp_install(&mut app, &id, json, &private),
        Cmd::MpFirewall { id } => run_mp_firewall(&mut app, &id, json, &private),
        Cmd::MpHost { id, minutes } => run_mp_host(&mut app, &id, minutes, json, &private),
        Cmd::MpJoin {
            id,
            address,
            build,
            dry_run,
        } => run_mp_join(&mut app, &id, &address, build, dry_run, json, &private),
        Cmd::Help | Cmd::Version | Cmd::Settings => OK,
    }
}

/// The `mp` commands, whose output streamer mode masks.
fn is_mp(cmd: &Cmd) -> bool {
    matches!(
        cmd,
        Cmd::Mp
            | Cmd::MpServers { .. }
            | Cmd::MpChecks { .. }
            | Cmd::MpBuild { .. }
            | Cmd::MpInstall { .. }
            | Cmd::MpFirewall { .. }
            | Cmd::MpHost { .. }
            | Cmd::MpJoin { .. }
    )
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The launcher's answer to an action, or the failure to print.
fn act_value(app: &mut App, action: Action, private: &[String]) -> Result<Value, String> {
    match app.act(action) {
        Ok(Outcome::Value(v)) => Ok(v),
        Ok(_) => Ok(Value::Null),
        Err(error) => Err(crate::report::scrub(&error, private)),
    }
}

fn run_find(app: &mut App, folder: &str, json: bool, private: &[String]) -> i32 {
    wait_snapshot(app, false);
    let found = match act_value(
        app,
        Action::FindBuilds {
            folder: folder.to_string(),
        },
        private,
    ) {
        Ok(found) => found,
        Err(error) => return fail(FAILURE, &error, json),
    };
    let rows: Vec<Value> = found
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            json!({
                "folder": f["folder"],
                "repo": f["repo"],
                "name": f["name"],
                "kind": if f["checkout"] == true { "checkout" } else { "program" },
                "how": f["how"],
                "program": f["program"],
                "skip": f["skip"],
            })
        })
        .collect();
    let mut lines = vec![if rows.is_empty() {
        format!("No build of a listed project in {folder}.")
    } else {
        format!("Builds in {folder}:")
    }];
    for r in &rows {
        let skip = if r["skip"].is_null() {
            String::new()
        } else {
            format!("  (skipped: {})", r["skip"].to_string().trim_matches('"'))
        };
        lines.push(format!(
            "  {:<36} {:<8} {}{skip}",
            str_of(&r["repo"]),
            str_of(&r["kind"]),
            r["program"].as_str().unwrap_or("no program built"),
        ));
        lines.push(format!("    in {}", str_of(&r["folder"])));
    }
    out(
        json,
        json!({ "ok": true, "folder": folder, "found": rows }),
        lines,
        private,
    );
    OK
}

fn run_adopt(app: &mut App, folder: &str, repo: &str, json: bool, private: &[String]) -> i32 {
    wait_snapshot(app, false);
    let found = match act_value(
        app,
        Action::FindBuilds {
            folder: folder.to_string(),
        },
        private,
    ) {
        Ok(found) => found,
        Err(error) => return fail(FAILURE, &error, json),
    };
    let Some(pick) = found
        .as_array()
        .into_iter()
        .flatten()
        .find(|f| str_of(&f["repo"]).eq_ignore_ascii_case(repo))
        .cloned()
    else {
        return fail(
            FAILURE,
            &format!("No build of {repo} in that folder. Run: VILauncher cli find <folder>"),
            json,
        );
    };
    // The window's confirmed pick: the found build's own folder and project.
    let action: Action = match serde_json::from_value(json!({
        "type": "adopt_builds",
        "builds": [{ "folder": pick["folder"], "repo": pick["repo"] }],
    })) {
        Ok(action) => action,
        Err(error) => return fail(FAILURE, &error.to_string(), json),
    };
    let adopted = match act_value(app, action, private) {
        Ok(adopted) => adopted,
        Err(error) => return fail(FAILURE, &error, json),
    };
    let _ = app.snapshot();
    crate::settings_store::save(&app.saved, &mut String::new());
    let error = adopted[0]["error"].as_str().map(str::to_owned);
    if let Some(error) = error {
        return fail(FAILURE, &crate::report::scrub(&error, private), json);
    }
    let repo = str_of(&pick["repo"]).to_string();
    let kind = if pick["checkout"] == true {
        "linked in place"
    } else {
        "plays where it is"
    };
    out(
        json,
        json!({ "ok": true, "repo": repo, "folder": pick["folder"], "checkout": pick["checkout"], "program": pick["program"] }),
        vec![format!(
            "{repo} is taken in ({kind}): {}",
            str_of(&pick["folder"])
        )],
        private,
    );
    OK
}

fn run_mp_view(app: &mut App, json: bool, private: &[String]) -> i32 {
    wait_snapshot(app, false);
    let mut view = match act_value(app, Action::Mp, private) {
        Ok(view) => view,
        Err(error) => return fail(FAILURE, &error, json),
    };
    // The newest release tags come in the background: up to 8 s for them.
    let waiting = |view: &Value| {
        view["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|p| !p["repo"].is_null() && p["latest"].is_null())
    };
    for _ in 0..16 {
        if !waiting(&view) {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
        match act_value(app, Action::Mp, private) {
            Ok(again) => view = again,
            Err(_) => break,
        }
    }
    let projects: Vec<Value> = view["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            json!({
                "id": p["id"],
                "name": p["name"],
                "how": p["how"],
                "auto": p["auto"],
                "installed": p["installed"],
                "latest": p["latest"],
                "update": p["update"],
                "job": p["job"],
                "builds": p["builds"].as_array().into_iter().flatten().map(|b| b["repo"].clone()).collect::<Vec<_>>(),
                "server": p["server"],
            })
        })
        .collect();
    let mut lines = vec![format!(
        "Multiplayer (catalog checked {}), chosen build: {}",
        str_of(&view["checked"]),
        view["setup"]["build"].as_str().unwrap_or("none")
    )];
    lines.push(format!(
        "  {:<32} {:<9} {:<10} {:<14} {:<14} builds",
        "project", "how", "auto", "installed", "latest"
    ));
    for p in &projects {
        let builds: Vec<&str> = p["builds"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        lines.push(format!(
            "  {:<32} {:<9} {:<10} {:<14} {:<14} {}",
            str_of(&p["id"]),
            str_of(&p["how"]),
            str_of(&p["auto"]),
            p["installed"].as_str().unwrap_or("-"),
            p["latest"].as_str().unwrap_or("-"),
            if builds.is_empty() {
                "-".to_string()
            } else {
                builds.join(", ")
            }
        ));
    }
    let hosting = view["hosting"].clone();
    for h in hosting.as_array().into_iter().flatten() {
        lines.push(format!("Hosting: {} for {} s", str_of(&h["name"]), h["up"]));
    }
    let clashes = view["clashes"].clone();
    for c in clashes.as_array().into_iter().flatten() {
        let names: Vec<&str> = c["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        lines.push(format!(
            "Clash in {}: {}",
            str_of(&c["name"]),
            names.join(", ")
        ));
    }
    out(
        json,
        json!({
            "ok": true,
            "checked": view["checked"],
            "build": view["setup"]["build"],
            "projects": projects,
            "hosting": hosting,
            "clashes": clashes,
        }),
        lines,
        private,
    );
    OK
}

fn run_mp_servers(app: &mut App, again: bool, json: bool, private: &[String]) -> i32 {
    wait_snapshot(app, false);
    let found = match act_value(app, Action::MpServers { again }, private) {
        Ok(found) => found,
        Err(error) => return fail(FAILURE, &error, json),
    };
    let lists: Vec<Value> = found["lists"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| json!({ "project": l["project"], "name": l["name"], "ok": l["ok"], "count": l["count"], "error": l["error"] }))
        .collect();
    // No player names: the lists have none, and only these fields are printed.
    let servers: Vec<Value> = found["servers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            json!({
                "name": s["name"],
                "project": s["project"],
                "address": s["address"],
                "players": s["players"],
                "max_players": s["max_players"],
                "playable": s["playable"],
                "join_link": !s["join_link"].is_null(),
            })
        })
        .collect();
    let mut lines = vec!["Lists:".to_string()];
    for l in &lists {
        lines.push(format!(
            "  {:<28} {:>5}  {}",
            str_of(&l["project"]),
            l["count"],
            if l["ok"] == true {
                "ok".to_string()
            } else {
                format!("error: {}", l["error"].as_str().unwrap_or("unknown"))
            }
        ));
    }
    lines.push(format!("Servers ({}):", servers.len()));
    for s in &servers {
        let max = s["max_players"]
            .as_u64()
            .map(|m| m.to_string())
            .unwrap_or_else(|| "?".into());
        lines.push(format!(
            "  {:<24} {:>4}/{:<4} {:<8} {:<9} {}",
            str_of(&s["project"]),
            s["players"],
            max,
            if s["playable"] == true {
                "playable"
            } else {
                "-"
            },
            if s["join_link"] == true {
                "link"
            } else {
                "no link"
            },
            str_of(&s["name"])
        ));
    }
    out(
        json,
        json!({ "ok": true, "read_at": found["read_at"], "lists": lists, "servers": servers }),
        lines,
        private,
    );
    OK
}

/// The Multiplayer context, with `build` (a repo) as the chosen build when given.
fn mp_context_for(
    app: &App,
    build: Option<String>,
) -> Result<crate::multiplayer::online::Context, String> {
    let mut ctx = app.mp_context();
    if let Some(repo) = build {
        let Some(b) = ctx
            .builds
            .iter()
            .find(|b| b.repo.eq_ignore_ascii_case(&repo))
        else {
            return Err(format!("{repo} is not an installed build."));
        };
        ctx.chosen = Some(b.repo.clone());
    }
    Ok(ctx)
}

fn check_rows(checks: &[crate::multiplayer::online::Check]) -> (Vec<Value>, Vec<String>) {
    let rows: Vec<Value> = checks
        .iter()
        .map(|c| {
            let v = serde_json::to_value(c).unwrap_or(Value::Null);
            json!({
                "id": v["id"],
                "state": v["state"],
                "line": v["line"],
                "fix": v["fix"]["kind"],
            })
        })
        .collect();
    let lines = rows
        .iter()
        .map(|r| {
            let fix = r["fix"]
                .as_str()
                .map(|f| format!("  [fix: {f}]"))
                .unwrap_or_default();
            format!(
                "  {:<15} {:<8} {}{fix}",
                str_of(&r["id"]),
                str_of(&r["state"]),
                str_of(&r["line"])
            )
        })
        .collect();
    (rows, lines)
}

fn run_mp_checks(app: &mut App, build: Option<String>, json: bool, private: &[String]) -> i32 {
    use crate::multiplayer::online::{self, CheckId, State};
    wait_snapshot(app, false);
    let ctx = match mp_context_for(app, build) {
        Ok(ctx) => ctx,
        Err(error) => return fail(FAILURE, &error, json),
    };
    online::check_start(&ctx, true, std::sync::Arc::new(|| {}));
    let net = [CheckId::Internet, CheckId::GithubLimit, CheckId::Lists];
    let mut setup = online::setup_view(&ctx);
    for _ in 0..160 {
        if !setup
            .checks
            .iter()
            .any(|c| net.contains(&c.id) && c.state == State::Running)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
        setup = online::setup_view(&ctx);
    }
    let (rows, mut lines) = check_rows(&setup.checks);
    lines.insert(
        0,
        format!(
            "Setup checks for {}:",
            setup.build.as_deref().unwrap_or("no build")
        ),
    );
    out(
        json,
        json!({ "ok": true, "build": setup.build, "checks": rows }),
        lines,
        private,
    );
    OK
}

fn notice_refused(app: &mut App, json: bool) -> Option<i32> {
    let snap = wait_snapshot(app, false);
    (snap["notice_accepted"] != true).then(|| {
        fail(
            REFUSED,
            "The legal notice was not accepted yet. Open VILauncher once and accept it.",
            json,
        )
    })
}

fn run_mp_build(app: &mut App, repo: &str, json: bool, private: &[String]) -> i32 {
    if let Some(code) = notice_refused(app, json) {
        return code;
    }
    let ctx = match mp_context_for(app, Some(repo.to_string())) {
        Ok(ctx) => ctx,
        Err(error) => return fail(REFUSED, &error, json),
    };
    let repo = ctx.chosen.unwrap_or_default();
    if let Err(error) = act_value(app, Action::MpSetupBuild { repo: repo.clone() }, private) {
        return fail(FAILURE, &error, json);
    }
    crate::settings_store::save(&app.saved, &mut String::new());
    out(
        json,
        json!({ "ok": true, "build": repo }),
        vec![format!("{repo} is now the build to play online with.")],
        private,
    );
    OK
}

fn run_mp_firewall(app: &mut App, id: &str, json: bool, private: &[String]) -> i32 {
    if let Some(code) = notice_refused(app, json) {
        return code;
    }
    let fix = crate::multiplayer::online::Fix::Firewall {
        project: id.to_string(),
    };
    if let Err(error) = act_value(app, Action::MpFix { fix }, private) {
        return fail(FAILURE, &error, json);
    }
    out(
        json,
        json!({ "ok": true, "project": id }),
        vec![format!(
            "Windows Firewall now lets {id}'s server in on home networks only. `mp checks` shows it."
        )],
        private,
    );
    OK
}

/// Follows the project's job until it ends, printing its progress. Its error when it failed.
fn wait_mp_job(id: &str, json: bool, log: &mut Vec<String>) -> Result<(), String> {
    use crate::multiplayer::Job;
    let mut shown = String::new();
    loop {
        let line = match crate::multiplayer::job_state(id) {
            Job::Idle => return Ok(()),
            Job::Failed { error } => return Err(error),
            Job::Working { what, done } => {
                let what = serde_json::to_value(what).unwrap_or(Value::Null);
                match done {
                    // Steps of 5 %, not every byte.
                    Some(d) => format!(
                        "{} {:>3} %",
                        str_of(&what),
                        ((d * 20.0).floor() * 5.0) as u32
                    ),
                    None => format!("{} ...", str_of(&what)),
                }
            }
        };
        if line != shown {
            if !json {
                println!("{line}");
                let _ = std::io::stdout().flush();
            }
            log.push(line.clone());
            shown = line;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn run_mp_install(app: &mut App, id: &str, json: bool, private: &[String]) -> i32 {
    if let Some(code) = notice_refused(app, json) {
        return code;
    }
    if let Err(error) = act_value(app, Action::MpInstall { id: id.to_string() }, private) {
        return fail(FAILURE, &error, json);
    }
    let mut log = Vec::new();
    if let Err(error) = wait_mp_job(id, json, &mut log) {
        return fail(FAILURE, &scrub_out(&error, private), json);
    }
    let view = act_value(app, Action::Mp, private).unwrap_or(Value::Null);
    let tag = view["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["id"] == id)
        .map(|p| p["installed"].clone())
        .unwrap_or(Value::Null);
    out(
        json,
        json!({ "ok": true, "project": id, "installed": tag, "progress": log }),
        vec![format!(
            "{id} {} is installed.",
            tag.as_str().unwrap_or("(unknown version)")
        )],
        private,
    );
    OK
}

/// Prints the lines added to `file` since `from` (its length before); the new length.
fn tail_new(file: &Path, from: u64, json: bool, log: &mut Vec<String>, private: &[String]) -> u64 {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(file) else {
        return from;
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    // A new file (the server started again): from its start.
    let from = if len < from { 0 } else { from };
    if len == from || f.seek(SeekFrom::Start(from)).is_err() {
        return from;
    }
    let mut bytes = Vec::new();
    let _ = f.take(len - from).read_to_end(&mut bytes);
    // Only whole lines; the rest is read next time.
    let Some(end) = bytes.iter().rposition(|b| *b == b'\n') else {
        return from;
    };
    for line in String::from_utf8_lossy(&bytes[..=end]).lines() {
        let line = scrub_out(line.trim_end_matches('\r'), private);
        if !json {
            println!("{line}");
        }
        log.push(line);
    }
    let _ = std::io::stdout().flush();
    from + end as u64 + 1
}

fn run_mp_host(app: &mut App, id: &str, minutes: u32, json: bool, private: &[String]) -> i32 {
    use crate::multiplayer as mp;
    if let Some(code) = notice_refused(app, json) {
        return code;
    }
    let ws = crate::launcher::workspace();
    let Ok(e) = mp::entry(id) else {
        return fail(USAGE, &format!("no multiplayer project {id}"), json);
    };
    let Some(spec) = mp::server_here(e) else {
        return fail(
            FAILURE,
            &format!("{} has no server for this system.", e.name),
            json,
        );
    };
    let mut log = Vec::new();
    if mp::server_tag(e, &ws).is_none() {
        if let Err(error) = act_value(app, Action::MpServerInstall { id: id.to_string() }, private)
        {
            let next = if spec.comes_with_client() {
                format!(" Its server comes with the client: VILauncher cli mp install {id} --yes")
            } else {
                String::new()
            };
            return fail(FAILURE, &format!("{error}{next}"), json);
        }
        if let Err(error) = wait_mp_job(id, json, &mut log) {
            return fail(FAILURE, &scrub_out(&error, private), json);
        }
    }
    // From here Ctrl-C and a closing terminal stop the server before the command line ends.
    crate::platform::catch_interrupt();
    if let Err(error) = act_value(
        app,
        Action::MpServer {
            id: id.to_string(),
            on: true,
        },
        private,
    ) {
        return fail(FAILURE, &error, json);
    }
    let file = mp::server_log(&ws, id);
    let ports: Vec<String> = spec
        .ports
        .iter()
        .map(|p| format!("{} {}", p.proto.to_ascii_uppercase(), p.port))
        .collect();
    let started = vec![
        format!("{} server started on {}.", e.name, ports.join(", ")),
        format!("Log: {}", file.display()),
        format!("Stops in {minutes} minute(s), when it exits, or on Ctrl-C."),
    ];
    if !json {
        for line in &started {
            println!("{}", scrub_out(line, private));
        }
    }
    let until = std::time::Instant::now() + Duration::from_secs(u64::from(minutes) * 60);
    let mut from = 0;
    let why = loop {
        from = tail_new(&file, from, json, &mut log, private);
        if !mp::server_running(id) {
            break "exited";
        }
        if crate::platform::interrupted() {
            break "interrupted";
        }
        if std::time::Instant::now() >= until {
            break "time";
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    mp::server_stop_wait(id, Duration::from_secs(8));
    tail_new(&file, from, json, &mut log, private);
    let end = match why {
        "exited" => format!("The {} server exited by itself.", e.name),
        "interrupted" => format!("Stopped the {} server (interrupted).", e.name),
        _ => format!("Stopped the {} server after {minutes} minute(s).", e.name),
    };
    let ok = why != "exited";
    if json {
        let keep = log.len().saturating_sub(400);
        out(
            true,
            json!({
                "ok": ok,
                "project": id,
                "ports": spec.ports,
                "log_file": file.display().to_string(),
                "ended": why,
                "log": &log[keep..],
            }),
            Vec::new(),
            private,
        );
    } else {
        println!("{}", scrub_out(&end, private));
    }
    if ok {
        OK
    } else {
        FAILURE
    }
}

fn command_line(command: &[String]) -> String {
    command
        .iter()
        .map(|a| {
            if a.contains(' ') {
                format!("\"{a}\"")
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn run_mp_join(
    app: &mut App,
    id: &str,
    address: &str,
    build: Option<String>,
    dry_run: bool,
    json: bool,
    private: &[String],
) -> i32 {
    use crate::multiplayer::online::{self, JoinState};
    if !dry_run {
        if let Some(code) = notice_refused(app, json) {
            return code;
        }
    } else {
        wait_snapshot(app, false);
    }
    let ctx = match mp_context_for(app, build) {
        Ok(ctx) => ctx,
        Err(error) => return fail(FAILURE, &error, json),
    };
    if dry_run {
        let dry = match online::join_dry_run(&ctx, id, Some(address.to_string())) {
            Ok(dry) => dry,
            Err(error) => return fail(FAILURE, &error, json),
        };
        let (rows, steps) = check_rows(&dry.steps);
        let mut lines = vec![format!(
            "Dry run: join {} on {} with {} (nothing runs)",
            dry.project,
            address,
            dry.build.as_deref().unwrap_or("no build")
        )];
        lines.extend(steps);
        if dry.install {
            lines.push("Would download and install the client first.".into());
        }
        if !dry.privacy.is_empty() {
            lines.push("Privacy:".into());
            lines.extend(dry.privacy.iter().map(|l| format!("  {l}")));
        }
        if !dry.env.is_empty() {
            lines.push("Would set on the client:".into());
            lines.extend(dry.env.iter().map(|l| format!("  {l}")));
        }
        if !dry.files.is_empty() {
            lines.push("Would write in the client's own settings:".into());
            lines.extend(dry.files.iter().map(|l| format!("  {l}")));
        }
        lines.push("Would run:".into());
        lines.extend(
            dry.commands
                .iter()
                .map(|c| format!("  {}", command_line(c))),
        );
        if let Some(hint) = &dry.hint {
            lines.push(format!("Then: {hint}"));
        }
        out(
            json,
            json!({
                "ok": dry.ok,
                "dry_run": true,
                "project": dry.project,
                "address": dry.address,
                "build": dry.build,
                "steps": rows,
                "install": dry.install,
                "commands": dry.commands,
                "hint": dry.hint,
                "name": dry.name,
                "privacy": dry.privacy,
                "env": dry.env,
                "files": dry.files,
            }),
            lines,
            private,
        );
        return if dry.ok { OK } else { FAILURE };
    }
    if let Err(error) = online::join_start(
        ctx,
        id,
        Some(address.to_string()),
        None,
        std::sync::Arc::new(|| {}),
    ) {
        return fail(FAILURE, &scrub_out(&error, private), json);
    }
    let mut log: Vec<String> = Vec::new();
    let say = |line: String, log: &mut Vec<String>| {
        let line = scrub_out(&line, private);
        if !json {
            println!("{line}");
            let _ = std::io::stdout().flush();
        }
        log.push(line);
    };
    let mut shown: Vec<(String, String, String)> = Vec::new();
    let mut hint_shown = false;
    let mut waiting_shown = false;
    let view = loop {
        let Some(view) = online::join_view() else {
            return fail(FAILURE, "The join was closed.", json);
        };
        let (rows, _) = check_rows(&view.steps);
        for r in rows {
            let key = (
                str_of(&r["id"]).to_string(),
                str_of(&r["state"]).to_string(),
                str_of(&r["line"]).to_string(),
            );
            if !shown.contains(&key) {
                let fix = r["fix"]
                    .as_str()
                    .map(|f| format!("  [fix: {f}]"))
                    .unwrap_or_default();
                say(
                    format!("{:<15} {:<8} {}{fix}", key.0, key.1, key.2),
                    &mut log,
                );
                shown.push(key);
            }
        }
        if let (Some(hint), false) = (&view.hint, hint_shown) {
            say(format!("Hint: {hint}"), &mut log);
            hint_shown = true;
        }
        match view.state {
            JoinState::Working => {}
            JoinState::WaitingGame => {
                if !waiting_shown {
                    say(
                        "The game is starting: waiting for it to close (Ctrl-C leaves it running)."
                            .into(),
                        &mut log,
                    );
                    waiting_shown = true;
                }
            }
            JoinState::Done | JoinState::Failed => break view,
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let failed = view.state == JoinState::Failed;
    match &view.problem {
        Some(p) => say(
            format!(
                "Problem: {} {}",
                p.code,
                p.line.as_deref().unwrap_or_default()
            ),
            &mut log,
        ),
        None if failed => say("Failed (see the steps above).".into(), &mut log),
        None => say("done".into(), &mut log),
    }
    if json {
        let mut data = json!({
            "ok": !failed,
            "project": id,
            "address": address,
            "state": view.state,
            "steps": check_rows(&view.steps).0,
            "hint": view.hint,
            "problem": view.problem,
            "log": log,
        });
        scrub_value(&mut data, private);
        out(true, data, Vec::new(), private);
    }
    online::join_close();
    if failed {
        FAILURE
    } else {
        OK
    }
}

fn yes_no(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

fn deps_lines(report: &Value) -> Vec<String> {
    let mut lines = vec![format!(
        "Runtime on this PC ({}):",
        report["system"].as_str().unwrap_or("unknown")
    )];
    for d in report["deps"].as_array().into_iter().flatten() {
        let mark = if d["found"] == true {
            "ok     "
        } else if d["required"] == true {
            "MISSING"
        } else {
            "absent "
        };
        let detail = d["detail"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(|s| format!("  ({s})"))
            .unwrap_or_default();
        lines.push(format!(
            "  {mark} {}{detail}",
            d["name"].as_str().unwrap_or_default()
        ));
    }
    if let Some(program) = report["program"].as_str() {
        lines.push(format!(
            "Program: {program} ({})",
            report["program_kind"].as_str().unwrap_or("unknown")
        ));
        for l in report["libraries"].as_array().into_iter().flatten() {
            let found = l["path"].as_str().is_some();
            lines.push(format!(
                "  {} {}",
                if found { "ok     " } else { "MISSING" },
                l["name"].as_str().unwrap_or_default()
            ));
        }
    }
    for note in report["notes"].as_array().into_iter().flatten() {
        lines.push(format!("Note: {}", note.as_str().unwrap_or_default()));
    }
    lines
}

/// Starts a job, prints its log as it comes, and ends with its stage.
fn run_job(app: &mut App, kind: JobKind, repo: &str, json: bool, private: &[String]) -> i32 {
    let snap = wait_snapshot(app, false);
    let Some(project) = find_project(&snap, repo) else {
        return fail(REFUSED, &format!("no project {repo} in the list"), json);
    };
    let repo = project["repo"].as_str().unwrap_or(repo).to_string();
    if snap["notice_accepted"] != true {
        return fail(
            REFUSED,
            "The legal notice was not accepted yet. Open VILauncher once and accept it.",
            json,
        );
    }
    let trusted: Vec<String> = snap["settings"]["trusted"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect();
    if let Err(reason) = job_precheck(kind, project, &trusted) {
        return fail(REFUSED, &reason, json);
    }
    if app.job_running().0 {
        return fail(REFUSED, "Wait for the current job to finish.", json);
    }
    let started = match kind {
        JobKind::Install | JobKind::Update => app.act(Action::Install { repo: repo.clone() }),
        JobKind::Fix => app.act(Action::Fix { repo: repo.clone() }),
        JobKind::DevRun => app.act(Action::DevRun { repo: repo.clone() }),
        JobKind::Play => {
            // No window to ask about administrator rights for a launcher-based project's frame
            // rate: the command line plays without it.
            app.play_without_admin.insert(repo.clone());
            match app.act(Action::Play { repo: repo.clone() }) {
                Ok(Outcome::Value(answer)) => match play_next(&answer) {
                    PlayNext::Started => Ok(Outcome::Value(Value::Null)),
                    PlayNext::Saves => app.act(Action::StartWithSave {
                        repo: repo.clone(),
                        choice: SaveChoice::Continue,
                    }),
                    PlayNext::Refuse(reason) => return fail(REFUSED, &reason, json),
                },
                other => other,
            }
        }
    };
    if let Err(error) = started {
        return fail(REFUSED, &crate::report::scrub(&error, private), json);
    }
    let mut from = 0;
    let mut log = Vec::new();
    let mut seen_running = false;
    let (stage, failed) = loop {
        let _ = app.snapshot();
        let state = app.project_job_state(&repo);
        // An install runs as one of the parallel builds; every other job is the launcher's own.
        let view = if matches!(kind, JobKind::Install | JobKind::Update) {
            app.project_log_from(Some(&repo), from)
        } else {
            app.log_from(from)
        };
        from = view.from + view.lines.len();
        for line in view.lines {
            let line = crate::report::scrub(&line, private);
            if !json {
                println!("{line}");
            }
            log.push(line);
        }
        let _ = std::io::stdout().flush();
        match state {
            Some((true, _, _)) => seen_running = true,
            Some((false, stage, failed)) => break (stage, failed),
            // Not started (another job held the launcher): nothing ran.
            None if !seen_running => break (String::new(), true),
            None => break (String::new(), false),
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let _ = app.snapshot();
    crate::settings_store::save(&app.saved, &mut String::new());
    let stage = crate::report::scrub(&stage, private);
    let failed = failed || stage.to_ascii_lowercase().contains("fail");
    if json {
        let keep = log.len().saturating_sub(400);
        out(
            true,
            json!({
                "ok": !failed,
                "command": kind.word(),
                "repo": repo,
                "stage": stage,
                "failed": failed,
                "log": &log[keep..],
            }),
            Vec::new(),
            private,
        );
    } else {
        println!("STAGE: {stage}");
    }
    if failed {
        FAILURE
    } else {
        OK
    }
}

/// One test harness run: started like dev-run, followed until it ends, then its verdict.
/// Exit 0 pass, 4 fail, 3 error (or no verdict).
fn run_harness(
    app: &mut App,
    repo: &str,
    scenario: Option<String>,
    minutes: Option<u32>,
    json: bool,
    private: &[String],
) -> i32 {
    let snap = wait_snapshot(app, false);
    let Some(project) = find_project(&snap, repo) else {
        return fail(REFUSED, &format!("no project {repo} in the list"), json);
    };
    let repo = project["repo"].as_str().unwrap_or(repo).to_string();
    if snap["notice_accepted"] != true {
        return fail(
            REFUSED,
            "The legal notice was not accepted yet. Open VILauncher once and accept it.",
            json,
        );
    }
    if let Err(reason) = job_precheck(JobKind::DevRun, project, &[]) {
        return fail(REFUSED, &reason, json);
    }
    if app.job_running().0 {
        return fail(REFUSED, "Wait for the current job to finish.", json);
    }
    let started = app.act(Action::HarnessRun {
        repo: repo.clone(),
        scenario: scenario.unwrap_or_else(|| "boot".into()),
        minutes,
    });
    if let Err(error) = started {
        return fail(REFUSED, &crate::report::scrub(&error, private), json);
    }
    let mut from = 0;
    let mut log = Vec::new();
    loop {
        let _ = app.snapshot();
        let state = app.project_job_state(&repo);
        let view = app.log_from(from);
        from = view.from + view.lines.len();
        for line in view.lines {
            let line = crate::report::scrub(&line, private);
            if !json {
                println!("{line}");
            }
            log.push(line);
        }
        let _ = std::io::stdout().flush();
        if !matches!(state, Some((true, _, _))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = app.snapshot();
    let Some((verdict, file)) = app.harness_verdict() else {
        return fail(
            FAILURE,
            "The run ended without a verdict (see the log).",
            json,
        );
    };
    let code = match verdict.result {
        crate::harness::Outcome::Pass => OK,
        crate::harness::Outcome::Fail => VERDICT_FAIL,
        crate::harness::Outcome::Error => FAILURE,
    };
    let file = file.map(|f| f.display().to_string());
    let mut lines = vec![format!(
        "VERDICT: {} ({}, {} s)",
        verdict.result.word().to_uppercase(),
        verdict.scenario,
        verdict.duration_s
    )];
    lines.extend(verdict.reasons.iter().map(|r| format!("  {r}")));
    if let Some(file) = &file {
        lines.push(format!("Verdict file: {file}"));
    }
    let keep = log.len().saturating_sub(200);
    out(
        json,
        json!({
            "ok": code == OK,
            "command": "harness",
            "repo": repo,
            "result": verdict.result.word(),
            "verdict": verdict,
            "file": file,
            "log": &log[keep..],
        }),
        lines,
        private,
    );
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn cmd(line: &str) -> Cmd {
        parse(&args(line)).unwrap().cmd
    }

    #[test]
    fn parses_read_only_commands() {
        assert_eq!(cmd(""), Cmd::Help);
        assert_eq!(cmd("--help"), Cmd::Help);
        assert_eq!(cmd("status"), Cmd::Status);
        assert_eq!(cmd("projects"), Cmd::Projects { installed: false });
        assert_eq!(
            cmd("projects --installed"),
            Cmd::Projects { installed: true }
        );
        assert_eq!(
            cmd("logs a/b --tail 20"),
            Cmd::Logs {
                repo: "a/b".into(),
                tail: Some(20)
            }
        );
        assert_eq!(cmd("deps"), Cmd::Deps { repo: None });
        assert_eq!(
            cmd("deps a/b"),
            Cmd::Deps {
                repo: Some("a/b".into())
            }
        );
        let parsed = parse(&args("snapshot --json")).unwrap();
        assert!(parsed.json);
        assert_eq!(parsed.cmd, Cmd::Snapshot);
    }

    #[test]
    fn parses_changing_commands() {
        assert_eq!(
            cmd("dev-run a/b"),
            Cmd::Job {
                kind: JobKind::DevRun,
                repo: "a/b".into()
            }
        );
        assert_eq!(
            cmd("set verbose_builds true"),
            Cmd::Set {
                key: DevKey::VerboseBuilds,
                value: true
            }
        );
        assert!(cmd("fix a/b").changes());
        assert!(!cmd("status").changes());
    }

    #[test]
    fn parses_harness_commands() {
        assert_eq!(
            cmd("harness a/b --scenario soak --minutes 3"),
            Cmd::Harness {
                repo: "a/b".into(),
                scenario: Some("soak".into()),
                minutes: Some(3)
            }
        );
        assert!(cmd("harness a/b").changes());
        assert!(cmd("harness a/b").harness());
        assert!(!cmd("harness-list a/b").changes());
        assert!(cmd("harness-list a/b").harness());
        assert_eq!(
            cmd("harness-results a/b --last 5"),
            Cmd::HarnessResults {
                repo: "a/b".into(),
                last: Some(5)
            }
        );
        for line in [
            "harness",
            "harness a/b --scenario",
            "harness a/b --minutes 0",
            "harness a/b --last 2",
            "harness-results a/b --scenario boot",
            "status --last 3",
        ] {
            assert!(
                matches!(parse(&args(line)), Err(ParseError::Usage(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn usage_errors() {
        for line in [
            "nope",
            "fix",
            "fix a b",
            "status extra",
            "logs a/b --tail",
            "logs a/b --tail x",
            "status --tail 3",
            "status --installed",
            "status --bogus",
            "set verbose_builds maybe",
            "set colour true",
        ] {
            assert!(
                matches!(parse(&args(line)), Err(ParseError::Usage(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn set_refuses_the_warned_switches() {
        for line in ["set developer_mode true", "set agent_access false"] {
            assert!(
                matches!(parse(&args(line)), Err(ParseError::Refused(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn old_flags_are_aliases() {
        let run = |line: &str| from_process_args(&args(&format!("VILauncher {line}")));
        assert!(run("").is_none());
        assert_eq!(
            run("--fix a/b").unwrap().unwrap().cmd,
            Cmd::Job {
                kind: JobKind::Fix,
                repo: "a/b".into()
            }
        );
        assert!(matches!(run("--fix"), Some(Err(ParseError::Usage(_)))));
        let deps = run("--runtime-deps").unwrap().unwrap();
        assert_eq!(deps.cmd, Cmd::Deps { repo: None });
        assert!(deps.json);
        assert_eq!(run("--dump-snapshot").unwrap().unwrap().cmd, Cmd::Snapshot);
        assert_eq!(run("cli status --json").unwrap().unwrap().cmd, Cmd::Status);
    }

    #[test]
    fn changes_need_developer_mode_agent_access_and_no_window() {
        let s = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        assert!(change_allowed(&Value::Null, false)
            .unwrap_err()
            .contains("Developer mode is off"));
        assert!(change_allowed(&s(r#"{"developer_mode":true}"#), false)
            .unwrap_err()
            .contains("agent access is off"));
        assert!(
            change_allowed(&s(r#"{"developer_mode":true,"agent_access":true}"#), true)
                .unwrap_err()
                .contains("is running")
        );
        assert!(
            change_allowed(&s(r#"{"developer_mode":true,"agent_access":true}"#), false).is_ok()
        );
        // Agent access from before Developer mode existed counts as Developer mode.
        assert!(change_allowed(&s(r#"{"agent_access":true}"#), false).is_ok());
        assert!(change_allowed(&s(r#"{"agent_access":"yes"}"#), false).is_err());
    }

    #[test]
    fn job_prechecks() {
        let p = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        let fresh = p(r#"{"repo":"a/b","installed":false,"kind":"git","custom":false}"#);
        assert!(job_precheck(JobKind::Install, &fresh, &[]).is_err());
        assert!(job_precheck(JobKind::Install, &fresh, &["a/b".into()]).is_ok());
        assert!(job_precheck(JobKind::Update, &fresh, &["a/b".into()]).is_err());
        assert!(job_precheck(JobKind::Fix, &fresh, &[]).is_err());
        let zip = p(r#"{"repo":"a/z","installed":false,"kind":"zip","custom":false}"#);
        assert!(job_precheck(JobKind::Install, &zip, &[]).is_ok());
        let built = p(r#"{"repo":"a/b","installed":true,"kind":"git","runnable":true}"#);
        assert!(job_precheck(JobKind::Install, &built, &[]).is_err());
        assert!(job_precheck(JobKind::Update, &built, &[]).is_ok());
        assert!(job_precheck(JobKind::Play, &built, &[]).is_ok());
        let idle = p(r#"{"repo":"a/b","installed":true,"kind":"git","runnable":false}"#);
        assert!(job_precheck(JobKind::Play, &idle, &[]).is_err());
        assert!(job_precheck(JobKind::Fix, &idle, &[]).is_ok());
    }

    #[test]
    fn play_answers() {
        assert_eq!(play_next(&json!({"next":"started"})), PlayNext::Started);
        assert_eq!(play_next(&json!({"next":"saves"})), PlayNext::Saves);
        assert!(matches!(
            play_next(&json!({"next":"presets"})),
            PlayNext::Refuse(_)
        ));
        assert!(matches!(play_next(&Value::Null), PlayNext::Refuse(_)));
    }

    #[test]
    fn parses_find_and_adopt() {
        assert_eq!(
            cmd("find D:\\Downloads\\vodka --json"),
            Cmd::Find {
                folder: "D:\\Downloads\\vodka".into()
            }
        );
        assert!(!cmd("find x").changes());
        let adopt = cmd("adopt D:\\x --repo skuza-oss/vodka --yes");
        assert_eq!(
            adopt,
            Cmd::Adopt {
                folder: "D:\\x".into(),
                repo: "skuza-oss/vodka".into()
            }
        );
        assert!(adopt.changes());
        // Without --yes: refused, with what it would do.
        match parse(&args("adopt D:\\x --repo skuza-oss/vodka")) {
            Err(ParseError::Refused(text)) => {
                assert!(text.contains("skuza-oss/vodka") && text.contains("--yes"))
            }
            other => panic!("{other:?}"),
        }
        for line in [
            "find",
            "find a b",
            "adopt D:\\x --yes",
            "adopt --repo a/b --yes",
            "adopt D:\\x --repo",
            "find x --repo a/b",
            "find x --yes",
            "status --repo a/b",
        ] {
            assert!(
                matches!(parse(&args(line)), Err(ParseError::Usage(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn parses_mp_read_only_commands() {
        assert_eq!(cmd("mp"), Cmd::Mp);
        assert_eq!(cmd("mp --json"), Cmd::Mp);
        assert_eq!(cmd("mp servers"), Cmd::MpServers { again: false });
        assert_eq!(cmd("mp servers --again"), Cmd::MpServers { again: true });
        assert_eq!(cmd("mp checks"), Cmd::MpChecks { build: None });
        assert_eq!(
            cmd("mp checks --build skuza-oss/vodka"),
            Cmd::MpChecks {
                build: Some("skuza-oss/vodka".into())
            }
        );
        let dry = cmd("mp join vi-mp.vi-mp 127.0.0.1:7788 --dry-run --build skuza-oss/vodka");
        assert_eq!(
            dry,
            Cmd::MpJoin {
                id: "vi-mp.vi-mp".into(),
                address: "127.0.0.1:7788".into(),
                build: Some("skuza-oss/vodka".into()),
                dry_run: true
            }
        );
        // A dry run changes nothing: no --yes, no gate.
        for c in [&dry, &Cmd::Mp, &cmd("mp servers"), &cmd("mp checks")] {
            assert!(!c.changes(), "{c:?}");
        }
    }

    #[test]
    fn parses_mp_firewall() {
        assert_eq!(
            cmd("mp firewall vi-mp.vi-mp --yes"),
            Cmd::MpFirewall {
                id: "vi-mp.vi-mp".into()
            }
        );
        assert!(Cmd::MpFirewall { id: "x".into() }.changes());
    }

    #[test]
    fn parses_mp_changing_commands() {
        assert_eq!(
            cmd("mp build skuza-oss/vodka --yes"),
            Cmd::MpBuild {
                repo: "skuza-oss/vodka".into()
            }
        );
        assert_eq!(
            cmd("mp install vi-mp.vi-mp --yes"),
            Cmd::MpInstall {
                id: "vi-mp.vi-mp".into()
            }
        );
        assert_eq!(
            cmd("mp host vi-mp.vi-mp --yes"),
            Cmd::MpHost {
                id: "vi-mp.vi-mp".into(),
                minutes: 60
            }
        );
        assert_eq!(
            cmd("mp host vi-mp.vi-mp --minutes 5 --yes"),
            Cmd::MpHost {
                id: "vi-mp.vi-mp".into(),
                minutes: 5
            }
        );
        let join = cmd("mp join vi-mp.vi-mp example.org:7788 --yes");
        assert_eq!(
            join,
            Cmd::MpJoin {
                id: "vi-mp.vi-mp".into(),
                address: "example.org:7788".into(),
                build: None,
                dry_run: false
            }
        );
        for line in [
            "mp build a/b --yes",
            "mp install vi-mp.vi-mp --yes",
            "mp host vi-mp.vi-mp --yes",
            "mp join vi-mp.vi-mp 127.0.0.1:7788 --yes",
        ] {
            assert!(cmd(line).changes(), "{line}");
        }
        // Without --yes: refused (exit 1), saying what it would do.
        for line in [
            "mp build a/b",
            "mp install vi-mp.vi-mp",
            "mp host vi-mp.vi-mp --minutes 2",
            "mp join vi-mp.vi-mp 127.0.0.1:7788",
        ] {
            match parse(&args(line)) {
                Err(ParseError::Refused(text)) => assert!(text.contains("--yes"), "{line}"),
                other => panic!("{line}: {other:?}"),
            }
        }
    }

    #[test]
    fn mp_usage_errors() {
        for line in [
            "mp nope",
            "mp servers extra",
            "mp checks a/b",
            "mp build",
            "mp install",
            "mp install nobody.nothing --yes",
            "mp host vi-mp.vi-mp --minutes 0 --yes",
            "mp host vi-mp.vi-mp --minutes x --yes",
            "mp join vi-mp.vi-mp --yes",
            "mp join vi-mp.vi-mp not-an-address --yes",
            "mp join vi-mp.vi-mp 127.0.0.1:0 --dry-run",
            "mp join nobody.nothing 127.0.0.1:7788 --dry-run",
            "mp servers --build a/b",
            "mp servers --dry-run",
            "mp checks --again",
            "mp checks --yes",
            "mp install vi-mp.vi-mp --minutes 3 --yes",
            "mp build --build a/b --yes",
            "status --again",
            "status --dry-run",
            "projects --yes",
            "harness a/b --yes",
        ] {
            assert!(
                matches!(parse(&args(line)), Err(ParseError::Usage(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn help_lists_the_new_commands() {
        for word in [
            "find <folder>",
            "adopt <folder> --repo",
            "mp servers",
            "mp checks",
            "mp build",
            "mp install",
            "mp host",
            "mp join",
            "--dry-run",
        ] {
            assert!(HELP.contains(word), "{word}");
        }
    }

    #[test]
    fn shims_run_cli() {
        let shims = shims(Path::new("/opt/VI Launcher/VILauncher"));
        assert_eq!(shims.len(), 1);
        let (name, text) = &shims[0];
        assert!(text.contains(" cli "));
        if cfg!(windows) {
            assert_eq!(*name, "vilauncher.cmd");
            assert!(text.contains("%*"));
        } else {
            assert_eq!(*name, "vilauncher");
            assert!(text.starts_with("#!/bin/sh\n"));
            assert!(text.contains("'/opt/VI Launcher/VILauncher' cli \"$@\""));
        }
    }
}
