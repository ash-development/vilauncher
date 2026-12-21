//! Keystone (github.com/dazacode/keystone, MIT OR Apache-2.0): the open mod loader for GTA VI,
//! and the launcher's only way to mods. A mod is a folder with a `mod.json` in
//! `<game folder>\mods\<id>\`; Keystone checks the mods, loads them through the port's own
//! mods hook (`LARP_MODS_DIR` on larp and its forks) and sets aside the one that crashed the
//! game. The launcher only runs its `keystone` program; it never writes a mod itself.
//!
//! - [`find`]: the launcher's own copy in `<workspace>\tools\keystone\`, else one on the PATH.
//!   Windows only, as Keystone is.
//! - [`install`]: when the player presses Install, `keystone-win64.zip` from the newest
//!   release of dazacode/keystone on GitHub, checked against the `.sha256` file published
//!   beside it, and `keystone.exe` with `keystone-loader.dll` unpacked together.
//! - [`before_play`] / [`after_play`]: Play of a larp-family build with mods on runs
//!   `keystone prepare` (the loader and the load list; its environment goes to the game) and,
//!   once the game closed, `keystone settle` with its exit code. Keystone 0.2.0 has both. When
//!   `prepare` fails the game starts without mods: mods never stop Play.
//! - [`view`]: the Mods tab, from `keystone list --json` and `keystone doctor --json`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

/// Where Keystone is published.
pub(crate) const REPO: &str = "dazacode/keystone";
/// Its Windows download on each release, with `<ASSET>.sha256` beside it.
const ASSET: &str = "keystone-win64.zip";
const PROGRAM: &str = "keystone.exe";
const LOADER: &str = "keystone-loader.dll";
/// The largest file taken out of the download.
const FILE_LIMIT: u64 = 64 * 1024 * 1024;
/// The first version that loads mods on every larp-family port: 0.2.0 brought `prepare` and
/// `settle`, 0.3.0 larp and larp-more-better, which ignore `LARP_MODS_DIR`. An older one still
/// runs; the Mods tab offers the update.
const PLAY_VERSION: (u64, u64, u64) = (0, 3, 0);
/// `keystone doctor`'s finding for a missing port of its own. The launcher passes the port's
/// folder at each start, so it means nothing here.
const NO_PORT: &str = "no port set";

/// The launcher's own copy of Keystone.
pub(crate) fn tools_dir() -> PathBuf {
    crate::launcher::workspace().join("tools").join("keystone")
}

/// Keystone on this PC.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub program: PathBuf,
    /// The launcher's own copy (Install put it there), not one on the PATH.
    pub managed: bool,
}

/// Keystone's program: the launcher's copy, else the PATH's. None off Windows and in tests.
pub(crate) fn find() -> Option<Found> {
    if !cfg!(windows) || cfg!(test) {
        return None;
    }
    find_in(&tools_dir(), std::env::var_os("PATH").as_deref())
}

fn find_in(tools: &Path, path: Option<&std::ffi::OsStr>) -> Option<Found> {
    let managed = tools.join(PROGRAM);
    if managed.is_file() {
        return Some(Found {
            program: managed,
            managed: true,
        });
    }
    std::env::split_paths(path?)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(PROGRAM))
        .find(|file| file.is_file())
        .map(|program| Found {
            program,
            managed: false,
        })
}

/// `keystone --version` (`keystone 0.2.0`), read once per program and change.
fn version(program: &Path) -> Option<String> {
    type Seen = BTreeMap<PathBuf, (Option<std::time::SystemTime>, Option<String>)>;
    static SEEN: Mutex<Seen> = Mutex::new(BTreeMap::new());
    let modified = std::fs::metadata(program).and_then(|m| m.modified()).ok();
    if let Some((at, v)) = SEEN.lock().unwrap().get(program) {
        if *at == modified {
            return v.clone();
        }
    }
    let mut c = Command::new(program);
    c.arg("--version");
    crate::hide_window(&mut c);
    let v = c
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| parse_version(&String::from_utf8_lossy(&out.stdout)));
    SEEN.lock()
        .unwrap()
        .insert(program.to_path_buf(), (modified, v.clone()));
    v
}

/// The version in `keystone --version`'s line: its last word, digits, dots and dashes.
fn parse_version(text: &str) -> Option<String> {
    let v = text.split_whitespace().last()?.trim_start_matches('v');
    (!v.is_empty()
        && v.len() <= 32
        && v.starts_with(|c: char| c.is_ascii_digit())
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c)))
    .then(|| v.to_owned())
}

fn version_key(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// A version older than [`PLAY_VERSION`].
fn too_old(v: Option<&str>) -> bool {
    v.and_then(version_key).is_some_and(|k| k < PLAY_VERSION)
}

/// A mod id as Keystone writes them (`author.name`): checked before it becomes an argument.
pub(crate) fn is_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Runs `keystone <args> --game <game> --json` and reads its answer. Keystone's exit codes:
/// 0 ok, 1 refused, 2 usage error, 3 failure; on an error it prints `{"error": ...}`.
pub(crate) fn run(program: &Path, game: &Path, args: &[&str]) -> Result<Value, String> {
    let mut c = Command::new(program);
    c.args(args).arg("--game").arg(game).arg("--json");
    crate::hide_window(&mut c);
    let out = c
        .output()
        .map_err(|error| format!("could not start Keystone: {error}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let answer: Option<Value> = serde_json::from_str(text.trim()).ok();
    if out.status.success() {
        return answer.ok_or_else(|| "Keystone's answer could not be read".to_owned());
    }
    let said = answer
        .as_ref()
        .and_then(|v| v["error"].as_str())
        .map(str::to_owned)
        .or_else(|| {
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.trim().trim_start_matches("keystone: ").to_owned())
        })
        .unwrap_or_else(|| format!("Keystone ended with {}", out.status));
    Err(said)
}

// --- Play -----------------------------------------------------------------------------------

/// `keystone prepare --json` (keystone PR #1, `play::Prepared`).
#[derive(Debug, Deserialize)]
struct Prepared {
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    planned: Vec<String>,
    #[serde(default)]
    skipped: Vec<String>,
    #[serde(default)]
    needs_port_features: Vec<String>,
    /// For the player, such as a port that cannot load mods (Keystone 0.3.0).
    #[serde(default)]
    warnings: Vec<String>,
}

/// `keystone settle --json` (`play::Outcome`).
#[derive(Debug, Deserialize)]
struct Outcome {
    #[serde(default)]
    planned: Vec<String>,
    #[serde(default)]
    crashed: bool,
    /// The mod blamed for a crash, and why.
    #[serde(default)]
    blamed: Option<(String, String)>,
    #[serde(default)]
    set_aside: Vec<String>,
    /// Whether the port loaded Keystone at all (Keystone 0.3.0; missing before).
    #[serde(default)]
    loader_ran: Option<bool>,
}

/// A variable `prepare` may hand the game: the port's (`LARP_`) or Keystone's own.
fn takes_env(name: &str) -> bool {
    (name.starts_with("LARP_") || name.starts_with("KEYSTONE_"))
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn names(ids: &[String]) -> String {
    if ids.is_empty() {
        "none".into()
    } else {
        ids.join(", ")
    }
}

/// Before the start: `keystone prepare` for the game folder, with the port's folder (where it
/// writes crash reports). Its environment goes to `c`. Whether the mods are prepared; when not,
/// `say` heard why and the game starts without them.
pub(crate) fn before_play(
    program: &Path,
    game: &Path,
    exe: &Path,
    c: &mut Command,
    say: &dyn Fn(String),
) -> bool {
    let port = exe.parent().map(|dir| dir.to_string_lossy().into_owned());
    let mut args = vec!["prepare"];
    if let Some(port) = &port {
        args.extend(["--port-dir", port.as_str()]);
    }
    let prepared = run(program, game, &args).and_then(|answer| {
        serde_json::from_value::<Prepared>(answer).map_err(|error| error.to_string())
    });
    let prepared = match prepared {
        Ok(prepared) => prepared,
        Err(error) => {
            say(format!(
                "Keystone could not prepare the mods, so the game starts without them: {error}"
            ));
            return false;
        }
    };
    for (name, value) in &prepared.env {
        if takes_env(name) {
            c.env(name, value);
        }
    }
    say(format!(
        "Keystone: loading {} mod(s): {}. Left out: {}.",
        prepared.planned.len(),
        names(&prepared.planned),
        names(&prepared.skipped)
    ));
    if !prepared.needs_port_features.is_empty() {
        say(format!(
            "Keystone: {} need port features this build does not have; they load, but may not do everything.",
            names(&prepared.needs_port_features)
        ));
    }
    for warning in &prepared.warnings {
        say(format!("Keystone: {warning}"));
    }
    true
}

/// After the game closed: `keystone settle` with its exit code, and a line naming the mod set
/// aside for a crash.
pub(crate) fn after_play(
    program: &Path,
    game: &Path,
    exe: &Path,
    code: Option<i32>,
    say: &dyn Fn(String),
) {
    let Some(code) = code else {
        say(
            "Keystone: the game's exit code is not known, so the mods' results were not recorded."
                .into(),
        );
        return;
    };
    let code = format!("0x{:08X}", code as u32);
    let port = exe.parent().map(|dir| dir.to_string_lossy().into_owned());
    let mut args = vec!["settle", "--exit-code", code.as_str()];
    if let Some(port) = &port {
        args.extend(["--port-dir", port.as_str()]);
    }
    let outcome = run(program, game, &args).and_then(|answer| {
        serde_json::from_value::<Outcome>(answer).map_err(|error| error.to_string())
    });
    match outcome {
        Ok(o) => {
            for line in outcome_lines(&o) {
                say(line);
            }
        }
        Err(error) => say(format!(
            "Keystone could not record the mods' results: {error}"
        )),
    }
}

fn outcome_lines(o: &Outcome) -> Vec<String> {
    let mut lines = Vec::new();
    if o.loader_ran == Some(false) && !o.planned.is_empty() {
        lines.push("Keystone: this build never loaded Keystone, so no mods ran.".into());
    }
    if let Some((id, why)) = &o.blamed {
        lines.push(format!(
            "Keystone: the crash was caused by the mod {id} ({why}). It is set aside and left out until it is fixed (Mods tab, Fix)."
        ));
    } else if o.crashed {
        lines.push("Keystone: the game crashed, but no mod was running code at the time.".into());
    }
    for id in &o.set_aside {
        if o.blamed.as_ref().is_none_or(|(blamed, _)| blamed != id) {
            lines.push(format!("Keystone: set aside the mod {id}."));
        }
    }
    if lines.is_empty() {
        lines.push("Keystone: recorded the mods' results.".into());
    }
    lines
}

// --- Install --------------------------------------------------------------------------------

/// The download's state, for the window.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Install {
    Idle,
    Downloading,
    Failed { error: String },
}

fn install_state() -> &'static Mutex<Install> {
    static STATE: OnceLock<Mutex<Install>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(Install::Idle))
}

/// Downloads and unpacks Keystone in the background; the window follows [`Install`] through
/// the view. The player pressed Install first.
pub(crate) fn install(changed: impl Fn() + Send + 'static) -> Result<(), String> {
    if !cfg!(windows) {
        return Err(msg_str!("Keystone runs on Windows only.").into());
    }
    {
        let mut state = install_state().lock().unwrap();
        if *state == Install::Downloading {
            return Ok(());
        }
        *state = Install::Downloading;
    }
    std::thread::spawn(move || {
        let result = install_now(
            &crate::launcher::workspace()
                .join("downloads")
                .join("keystone"),
        );
        *install_state().lock().unwrap() = match result {
            Ok(()) => Install::Idle,
            Err(error) => Install::Failed { error },
        };
        changed();
    });
    Ok(())
}

fn install_now(downloads: &Path) -> Result<(), String> {
    let failed = |error: String| msg!("Could not install Keystone: {error}");
    let release = crate::release::latest(REPO)
        .map_err(failed)?
        .ok_or_else(|| failed("it has no release on GitHub yet".into()))?;
    let sums = format!("{ASSET}.sha256");
    let zip = release.assets.iter().find(|a| a.name == ASSET);
    let sum = release.assets.iter().find(|a| a.name == sums);
    let (Some(zip), Some(sum)) = (zip, sum) else {
        return Err(failed(format!(
            "its release {} has no {ASSET} with {sums}",
            release.tag
        )));
    };
    std::fs::create_dir_all(downloads).map_err(|e| failed(e.to_string()))?;
    let zip_path = downloads.join(ASSET);
    let sum_path = downloads.join(&sums);
    crate::release::download(sum, &sum_path, &|_| {}).map_err(failed)?;
    crate::release::download(zip, &zip_path, &|_| {}).map_err(failed)?;
    let expected = std::fs::read_to_string(&sum_path)
        .ok()
        .and_then(|text| published_sha256(&text));
    let actual = sha256_file(&zip_path).map_err(|e| failed(e.to_string()))?;
    if expected.as_deref() != Some(actual.as_str()) {
        let _ = std::fs::remove_file(&zip_path);
        return Err(msg_str!(
            "The downloaded Keystone does not match its published SHA-256 checksum, so it was not installed."
        )
        .into());
    }
    unpack(&zip_path, &tools_dir()).map_err(failed)
}

/// The SHA-256 in a `.sha256` file (`<hex>  keystone-win64.zip`), lowercase.
fn published_sha256(text: &str) -> Option<String> {
    let hex = text
        .trim_start_matches('\u{feff}')
        .split_whitespace()
        .next()?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

pub(crate) fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(digest
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Takes `keystone.exe` and `keystone-loader.dll` out of the download (at its top or in one
/// folder) into `to`, both or neither: they go to `<to>.new` first, which then replaces `to`.
fn unpack(zip: &Path, to: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let fresh = to.with_extension("new");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    for want in [PROGRAM, LOADER] {
        let index = (0..archive.len())
            .find(|&i| {
                archive.by_index(i).ok().is_some_and(|entry| {
                    entry.is_file()
                        && entry.enclosed_name().is_some_and(|name| {
                            name.components().count() <= 2
                                && name
                                    .file_name()
                                    .is_some_and(|n| n.eq_ignore_ascii_case(want))
                        })
                })
            })
            .ok_or_else(|| format!("{ASSET} has no {want}"))?;
        let entry = archive.by_index(index).map_err(|e| e.to_string())?;
        if entry.size() > FILE_LIMIT {
            return Err(format!("{want} in {ASSET} is too large"));
        }
        let mut out = std::fs::File::create(fresh.join(want)).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry.take(FILE_LIMIT), &mut out).map_err(|e| e.to_string())?;
    }
    if to.exists() {
        std::fs::remove_dir_all(to).map_err(|e| {
            format!(
                "the old copy in {} is in use ({e}); close Keystone and try again",
                to.display()
            )
        })?;
    }
    std::fs::rename(&fresh, to).map_err(|e| e.to_string())
}

// --- The Mods tab ---------------------------------------------------------------------------

/// The Mods tab (`Action::Keystone`).
#[derive(Debug, Serialize)]
pub(crate) struct View {
    /// Keystone runs on this system (Windows only).
    pub available: bool,
    pub installed: bool,
    /// The launcher's own copy (Install updates it), not one on the PATH.
    pub managed: bool,
    pub version: Option<String>,
    /// Older than 0.3.0, the first to load mods on every larp-family port.
    pub outdated: bool,
    pub install: Install,
    /// The game folder is set (Settings): the mods live in it.
    pub game_folder: bool,
    /// The larp-family builds installed, each with its mods switch.
    pub builds: Vec<BuildView>,
    pub mods: Vec<ModView>,
    /// `keystone doctor`'s findings.
    pub findings: Vec<Finding>,
    /// Why the list could not be read, when it could not.
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct BuildView {
    pub repo: String,
    pub name: String,
    /// Play loads Keystone's mods for it.
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ModView {
    pub id: String,
    /// From its `mod.json`, else its id.
    pub name: String,
    pub version: Option<String>,
    /// `ok`, `broken`, `set-aside` or `disabled` (Keystone's words).
    pub state: String,
    pub problems: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(crate) struct Finding {
    pub level: String,
    pub what: String,
    pub fix: String,
}

/// A mod in `keystone list --json` (`state::Verdict`).
#[derive(Deserialize)]
struct Verdict {
    id: String,
    state: String,
    #[serde(default)]
    problems: Vec<String>,
}

/// The `mods` folder of the game folder, made when missing.
pub(crate) fn mods_folder(game: &Path) -> Result<PathBuf, String> {
    if game.as_os_str().is_empty() || !game.is_dir() {
        return Err(msg_str!("Choose the game folder in Settings first.").into());
    }
    let mods = game.join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    Ok(mods)
}

/// A mod's name and version from its `mod.json` (on, or off in `mods\.disabled\`).
fn manifest(game: &Path, id: &str) -> (Option<String>, Option<String>) {
    let mods = game.join("mods");
    let text = [mods.join(id), mods.join(".disabled").join(id)]
        .iter()
        .find_map(|dir| std::fs::read_to_string(dir.join("mod.json")).ok());
    let value: Option<Value> =
        text.and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok());
    let field = |key: &str| {
        value
            .as_ref()
            .and_then(|v| v[key].as_str())
            .map(|s| s.chars().take(80).collect::<String>())
            .filter(|s| !s.trim().is_empty())
    };
    (field("name"), field("version"))
}

fn mods_of(game: &Path, list: Value) -> Result<Vec<ModView>, String> {
    let verdicts: Vec<Verdict> = serde_json::from_value(list).map_err(|e| e.to_string())?;
    Ok(verdicts
        .into_iter()
        .map(|v| {
            let (name, version) = manifest(game, &v.id);
            ModView {
                name: name.unwrap_or_else(|| v.id.clone()),
                version,
                state: v.state,
                problems: v.problems,
                id: v.id,
            }
        })
        .collect())
}

/// `keystone doctor`'s findings without the one about a port of its own ([`NO_PORT`]).
fn findings_here(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.retain(|f| f.what != NO_PORT);
    findings
}

/// The Mods tab: Keystone, the builds, and the game folder's mods as Keystone sees them.
pub(crate) fn view(game: &Path, builds: Vec<BuildView>) -> View {
    let found = find();
    let version = found.as_ref().and_then(|f| version(&f.program));
    let game_folder = !game.as_os_str().is_empty() && game.is_dir();
    let (mut mods, mut findings, mut error) = (Vec::new(), Vec::new(), None);
    if let (Some(f), true) = (&found, game_folder) {
        match run(&f.program, game, &["list"]).and_then(|list| mods_of(game, list)) {
            Ok(list) => mods = list,
            Err(e) => error = Some(e),
        }
        if error.is_none() {
            findings = run(&f.program, game, &["doctor"])
                .ok()
                .and_then(|d| serde_json::from_value(d).ok())
                .map(findings_here)
                .unwrap_or_default();
        }
    }
    View {
        available: cfg!(windows),
        installed: found.is_some(),
        managed: found.as_ref().is_some_and(|f| f.managed),
        outdated: too_old(version.as_deref()),
        version,
        install: install_state().lock().unwrap().clone(),
        game_folder,
        builds,
        mods,
        findings,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder under the system temp dir; never the real workspace.
    fn scratch(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let root = std::env::temp_dir().join(format!(
            "vilauncher-keystone-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn keystone_is_found_in_the_tools_folder_before_the_path() {
        let t = scratch("find");
        let (tools, on_path) = (t.as_path().join("tools"), t.as_path().join("bin"));
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::create_dir_all(&on_path).unwrap();
        let path = std::env::join_paths([&on_path]).unwrap();
        assert_eq!(find_in(&tools, Some(&path)), None);
        std::fs::write(on_path.join(PROGRAM), b"x").unwrap();
        assert_eq!(
            find_in(&tools, Some(&path)),
            Some(Found {
                program: on_path.join(PROGRAM),
                managed: false
            })
        );
        std::fs::write(tools.join(PROGRAM), b"x").unwrap();
        assert!(find_in(&tools, Some(&path)).unwrap().managed);
    }

    #[test]
    fn keystone_versions_and_ids() {
        assert_eq!(parse_version("keystone 0.2.0\n").as_deref(), Some("0.2.0"));
        assert_eq!(parse_version("keystone v0.1.0").as_deref(), Some("0.1.0"));
        assert_eq!(parse_version("keystone"), None);
        assert!(too_old(Some("0.2.0")) && !too_old(Some("0.3.0")) && !too_old(None));
        assert!(!too_old(Some("1.0.0-beta.1")));
        assert!(is_id("modpapi.scripthook-vi") && is_id("a.b_c"));
        assert!(!is_id("--yes") && !is_id("") && !is_id("a b") && !is_id("..\\x"));
    }

    #[test]
    fn keystone_sha256_file_and_env() {
        let hex = "ab".repeat(32);
        assert_eq!(
            published_sha256(&format!("{}  keystone-win64.zip\n", hex.to_uppercase())),
            Some(hex)
        );
        assert_eq!(published_sha256("nope keystone-win64.zip"), None);
        assert!(takes_env("LARP_MODS_DIR") && takes_env("KEYSTONE_X"));
        assert!(!takes_env("PATH") && !takes_env("LARP_mods") && !takes_env("VICTORY_X"));
    }

    #[test]
    fn keystone_unpacks_the_program_and_the_loader_together() {
        use std::io::Write;
        let t = scratch("unpack");
        let zip_path = t.as_path().join(ASSET);
        let write = |names: &[&str]| {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            for name in names {
                w.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                w.write_all(name.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        };
        let to = t.as_path().join("tools").join("keystone");
        write(&["keystone.exe"]);
        assert!(unpack(&zip_path, &to).is_err());
        assert!(!to.exists());
        write(&["keystone.exe", "keystone-loader.dll", "README.md"]);
        unpack(&zip_path, &to).unwrap();
        assert!(to.join(PROGRAM).is_file() && to.join(LOADER).is_file());
        assert!(!to.join("README.md").exists());
    }

    #[test]
    fn keystone_names_the_mod_set_aside_for_a_crash() {
        let o: Outcome = serde_json::from_str(
            r#"{"planned":["a.lib","a.bad"],"skipped":[],"exit_code":-1073741819,"crashed":true,
            "blamed":["a.bad","access violation in its own code"],"set_aside":["a.bad"],"port_log":""}"#,
        )
        .unwrap();
        let lines = outcome_lines(&o);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("a.bad") && lines[0].contains("set aside"));
        let clean: Outcome = serde_json::from_str(
            r#"{"planned":[],"skipped":[],"exit_code":0,"crashed":false,"blamed":null,"set_aside":[],"port_log":""}"#,
        )
        .unwrap();
        assert_eq!(
            outcome_lines(&clean),
            ["Keystone: recorded the mods' results."]
        );
        let p: Prepared = serde_json::from_str(
            r#"{"env":{"LARP_MODS_DIR":"G:\\game\\mods\\.keystone\\boot"},"planned":["a.lib"],
            "skipped":["a.bad"],"needs_port_features":[],"loader":"G:\\x.dll"}"#,
        )
        .unwrap();
        assert_eq!(p.planned, ["a.lib"]);
        assert_eq!(p.env.len(), 1);
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn keystone_0_3_says_when_a_port_loads_no_mods() {
        let outcome = |text: &str| outcome_lines(&serde_json::from_str::<Outcome>(text).unwrap());
        let lines = outcome(r#"{"planned":["a.lib"],"crashed":false,"loader_ran":false}"#);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("no mods ran"));
        let recorded = ["Keystone: recorded the mods' results."];
        assert_eq!(
            outcome(r#"{"planned":["a.lib"],"loader_ran":true}"#),
            recorded
        );
        assert_eq!(outcome(r#"{"planned":[],"loader_ran":false}"#), recorded);
        let p: Prepared =
            serde_json::from_str(r#"{"env":{},"warnings":["x.exe has no mods loading"]}"#).unwrap();
        assert_eq!(p.warnings, ["x.exe has no mods loading"]);
    }

    #[test]
    fn keystone_doctor_does_not_ask_for_a_port_of_its_own() {
        let findings: Vec<Finding> = serde_json::from_str(
            r#"[{"level":"error","what":"no port set","fix":"run `keystone setup`"},
            {"level":"warn","what":"a.bad is set aside: x","fix":"keystone log <id>"}]"#,
        )
        .unwrap();
        let left = findings_here(findings);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].level, "warn");
    }

    #[test]
    fn keystone_reads_mod_names_from_mod_json() {
        let t = scratch("manifest");
        let on = t.as_path().join("mods").join("a.one");
        let off = t.as_path().join("mods").join(".disabled").join("a.two");
        std::fs::create_dir_all(&on).unwrap();
        std::fs::create_dir_all(&off).unwrap();
        std::fs::write(
            on.join("mod.json"),
            r#"{"id":"a.one","name":"One","version":"1.0.0"}"#,
        )
        .unwrap();
        std::fs::write(off.join("mod.json"), "\u{feff}{\"name\":\"Two\"}").unwrap();
        let list = serde_json::json!([
            {"id":"a.one","state":"ok"},
            {"id":"a.two","state":"disabled"},
            {"id":"a.three","state":"broken","problems":["no mod.json"]}
        ]);
        let mods = mods_of(t.as_path(), list).unwrap();
        assert_eq!(mods[0].name, "One");
        assert_eq!(mods[0].version.as_deref(), Some("1.0.0"));
        assert_eq!(mods[1].name, "Two");
        assert_eq!(mods[2].name, "a.three");
        assert_eq!(mods[2].problems, ["no mod.json"]);
    }
}
