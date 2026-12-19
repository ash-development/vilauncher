//! The Multiplayer tab (docs/MULTIPLAYER.md): the community's multiplayer and co-op projects
//! from `multiplayer/catalog.json`, matched to the player's builds, with their clients and
//! servers installed from each project's own GitHub release. The launcher hosts nothing.
//!
//! - [`view`]: the tab. Never waits on the network: the newest release tags are read in a
//!   background thread and kept for [`LATEST_KEPT`].
//! - [`install`]: the client, by its `how`. A Keystone client becomes a mod folder,
//!   `<game>\mods\.disabled\<id>\` with a `mod.json` (off until the player turns it on for a
//!   build); a launcher or overlay client goes to `<workspace>\multiplayer\<id>\client\`.
//!   Every file is checked against the project's published SHA-256 list when it has one.
//! - [`server_install`] / [`server_start`] / [`server_stop`]: the project's server for this
//!   system in `<workspace>\multiplayer\<id>\server\`, its output in
//!   `<workspace>\logs\mp-<id>-server.log`. [`stop_all`] when the launcher exits.
//! - [`remove`]: the client's files and the project's folder.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

pub(crate) mod online;
pub(crate) mod privacy;

const CATALOG: &str = include_str!("../multiplayer/catalog.json");
/// How long a release tag read from GitHub is used before it is read again.
const LATEST_KEPT: Duration = Duration::from_secs(30 * 60);
/// The largest file taken out of an archive, and the most taken out of one in all.
const FILE_LIMIT: u64 = 4 * 1024 * 1024 * 1024;
const TOTAL_LIMIT: u64 = 16 * 1024 * 1024 * 1024;
/// Keystone clients (`how: keystone`: a mod folder with a written `mod.json`) are held: no
/// catalog project uses them now. Each project's own launcher already manages its files in the
/// build's mods folder, and a second manager there fights it (docs/MULTIPLAYER.md, "Rethink
/// after the first build"). FasterMP would load under Keystone through its `sixm_host.dll`
/// bridge, not `sixm.dll` alone. Until a client is packaged that way and tested in game, Install
/// refuses them ("Not available yet."), and Remove and the build switch leave the game's mods
/// folder alone.
pub(crate) const KEYSTONE_CLIENTS: bool = false;
/// The record of what the launcher installed, in the client and server folders.
const RECORD: &str = "installed.json";

/// Tells the window something changed (a job ended, a release tag was read).
pub(crate) type Changed = Arc<dyn Fn() + Send + Sync>;

// --- The catalog ----------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Catalog {
    #[serde(default)]
    pub checked: String,
    pub projects: Vec<Entry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    Multiplayer,
    Coop,
    LocalCoop,
}

/// How far the launcher drives a project (docs/MULTIPLAYER.md, "Play online").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Auto {
    Full,
    UntilGame,
    #[default]
    Guided,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum How {
    Keystone,
    Launcher,
    Overlay,
    Listed,
}

/// One file name or several (the catalog's `checksums`).
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Names {
    One(String),
    Many(Vec<String>),
}

fn names(n: &Option<Names>) -> Vec<String> {
    match n {
        None => Vec::new(),
        Some(Names::One(name)) => vec![name.clone()],
        Some(Names::Many(names)) => names.clone(),
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Entry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub team: String,
    #[serde(default)]
    pub repo: Option<String>,
    #[serde(default)]
    pub site: Option<String>,
    #[serde(default)]
    pub license: String,
    pub kind: Kind,
    #[serde(default)]
    pub auto: Auto,
    #[serde(default)]
    pub runtimes: Vec<String>,
    pub client: Client,
    #[serde(default)]
    pub server: Option<ServerSpec>,
    /// The client's SHA-256 lists among the release's files.
    #[serde(default)]
    checksums: Option<Names>,
    #[serde(default)]
    pub servers_page: Option<String>,
    #[serde(default)]
    pub logs: Vec<LogSpec>,
    #[serde(default)]
    pub notes: Vec<String>,
    /// The project's public server list.
    #[serde(default)]
    pub list: Option<ListSpec>,
    /// How the launcher joins one of its servers: a link its client registered. None: the
    /// window copies the address.
    #[serde(default)]
    pub join: Option<JoinKind>,
    /// File names its client leaves in a mods folder (`*` matches any run of characters), for
    /// [`clashes`].
    #[serde(default)]
    pub client_files: Vec<String>,
    /// What its client does with the player's data and the switches for it, read from its
    /// source (docs/MULTIPLAYER.md, "Privacy and streamer mode").
    #[serde(default)]
    pub privacy: Vec<privacy::Spec>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct ListSpec {
    pub url: String,
    pub format: Format,
}

/// The shape of a public server list (docs/MULTIPLAYER.md, "Server browser").
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    Vimp,
    Fastermp,
    Gottwoapples,
    Americasm,
    Leonidamp,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum JoinKind {
    Vimp,
    Americasm,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Client {
    pub how: How,
    /// Patterns (regex) for the release files to download; each must match one.
    #[serde(default)]
    pub assets: Vec<String>,
    /// Keystone clients: the DLL Keystone loads.
    #[serde(default)]
    pub entry: Option<String>,
    /// Launcher and overlay clients: the program Open starts.
    #[serde(default)]
    pub program: Option<String>,
    /// Only these files (`name`) and folders (`name/`) are taken from the download.
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct ServerSpec {
    /// `client`: the server comes in the client's own download (VI-MP's zip has
    /// `vimp-server.exe` and `server\server.cfg`): nothing more to download, and it runs from
    /// the client's folder. None: its own release file, from `assets`.
    #[serde(default)]
    pub from: Option<ServerFrom>,
    /// By system (`windows`, `linux`, `macos`): the release file's pattern.
    #[serde(default)]
    pub assets: BTreeMap<String, String>,
    #[serde(default)]
    pub program: BTreeMap<String, String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub ports: Vec<Port>,
    /// The server's SHA-256 lists (none: GitHub's own checksum only, when it gives one).
    #[serde(default)]
    checksums: Option<Names>,
    /// Lines set in the server's own config before every start so it stays off public lists
    /// and closed to the internet (docs/MULTIPLAYER.md, "Hosting is private by default").
    #[serde(default)]
    pub private: Vec<ConfigLine>,
    /// Arguments of the server program's own setup, run in its folder before each start and
    /// waited for (FasterMP's `init`: server.toml, admins.txt and its default resources, keeping
    /// what is there). A failed setup is written to the log and the server still starts.
    #[serde(default)]
    pub setup: Vec<String>,
}

/// `<key> <value>` in a server's line-based config (`server.cfg`), set before each start.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct ConfigLine {
    /// The config file, beside the server program. Missing: made from `<stem>.example.<ext>`
    /// or `<file>.example` when one is there, else left to the server (nothing is set).
    pub file: String,
    /// The line's start, such as `visibility` or `set sv_master`.
    pub key: String,
    pub value: String,
}

/// Sets `key value` in a line-based config: the first line that starts with the key (not a
/// comment) is replaced, else the line is added at the end. Whether the text changed.
pub(crate) fn set_config_line(text: &str, key: &str, value: &str) -> (String, bool) {
    let wanted = format!("{key} {value}");
    let mut done = false;
    let mut changed = false;
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let is_key = !done
            && trimmed
                .strip_prefix(key)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']));
        if is_key {
            done = true;
            if trimmed.trim_end() != wanted {
                changed = true;
            }
            out.push(wanted.clone());
        } else {
            out.push(line.to_owned());
        }
    }
    if !done {
        out.push(wanted);
        changed = true;
    }
    (out.join("\n") + "\n", changed)
}

/// The `private` lines of a server, in its folder `cwd`, before a start.
fn keep_server_private(spec: &ServerSpec, cwd: &Path) -> Result<(), String> {
    for line in &spec.private {
        let file = cwd.join(&line.file);
        if !file.is_file() {
            let path = Path::new(&line.file);
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let ext = path.extension().unwrap_or_default().to_string_lossy();
            let examples = [
                cwd.join(format!("{stem}.example.{ext}")),
                cwd.join(format!("{}.example", line.file)),
            ];
            match examples.iter().find(|p| p.is_file()) {
                Some(example) => {
                    std::fs::copy(example, &file).map_err(|e| e.to_string())?;
                }
                None => continue,
            }
        }
        let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let (new, changed) = set_config_line(&text, &line.key, &line.value);
        if changed {
            std::fs::write(&file, new).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ServerFrom {
    Client,
}

impl ServerSpec {
    pub(crate) fn comes_with_client(&self) -> bool {
        self.from == Some(ServerFrom::Client)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(crate) struct Port {
    pub port: u16,
    pub proto: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct LogSpec {
    pub name: String,
    /// `{local}`, `{roaming}`, `{mod}` or `{build}`, then `/`-separated folders.
    pub path: String,
}

pub(crate) fn catalog() -> &'static Catalog {
    static PARSED: OnceLock<Catalog> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(CATALOG).expect("multiplayer/catalog.json"))
}

pub(crate) fn entry(id: &str) -> Result<&'static Entry, String> {
    catalog()
        .projects
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| msg_str!("That project is not in the Multiplayer list.").into())
}

/// The project runs on a build of this runtime (`*`: any).
pub(crate) fn runs_on(e: &Entry, runtime: &str) -> bool {
    e.runtimes
        .iter()
        .any(|r| r == "*" || r.eq_ignore_ascii_case(runtime))
}

/// The server spec, when it has a download for this system (or comes with the client and has
/// a program for it).
pub(crate) fn server_here(e: &Entry) -> Option<&ServerSpec> {
    e.server.as_ref().filter(|s| {
        if s.comes_with_client() {
            s.program.contains_key(std::env::consts::OS)
        } else {
            s.assets.contains_key(std::env::consts::OS)
        }
    })
}

/// Every Keystone client but `id`: they all conflict with each other.
fn other_keystone_clients(id: &str) -> Vec<String> {
    catalog()
        .projects
        .iter()
        .filter(|e| e.client.how == How::Keystone && e.id != id)
        .map(|e| e.id.clone())
        .collect()
}

pub(crate) fn keystone_clients() -> impl Iterator<Item = &'static Entry> {
    catalog()
        .projects
        .iter()
        .filter(|e| e.client.how == How::Keystone)
}

// --- Places ---------------------------------------------------------------------------------

fn home(ws: &Path, id: &str) -> PathBuf {
    ws.join("multiplayer").join(id)
}

fn client_dir(ws: &Path, id: &str) -> PathBuf {
    home(ws, id).join("client")
}

fn server_dir(ws: &Path, id: &str) -> PathBuf {
    home(ws, id).join("server")
}

/// Where the server's files are: its own folder, or the client's when it comes with the client.
fn server_home(e: &Entry, ws: &Path) -> PathBuf {
    if e.server.as_ref().is_some_and(ServerSpec::comes_with_client) {
        client_dir(ws, &e.id)
    } else {
        server_dir(ws, &e.id)
    }
}

/// The server's release tag when it is there: its own download's, or the client's when the
/// server comes with the client (and the client has the server's program).
pub(crate) fn server_tag(e: &Entry, ws: &Path) -> Option<String> {
    let spec = e.server.as_ref()?;
    let dir = server_home(e, ws);
    let tag = read_record(&dir)?;
    if spec.comes_with_client() {
        let name = spec.program.get(std::env::consts::OS)?;
        find_file(&dir, name)?;
    }
    Some(tag)
}

pub(crate) fn server_log(ws: &Path, id: &str) -> PathBuf {
    ws.join("logs").join(format!("mp-{id}-server.log"))
}

/// A Keystone client's mod folder: `mods\<id>` (on) or `mods\.disabled\<id>` (off), when its
/// `mod.json` has this id.
pub(crate) fn mod_place(game: &Path, id: &str) -> Option<(PathBuf, bool)> {
    if game.as_os_str().is_empty() {
        return None;
    }
    let mods = game.join("mods");
    [
        (mods.join(id), true),
        (mods.join(".disabled").join(id), false),
    ]
    .into_iter()
    .find(|(dir, _)| mod_json_id(dir).as_deref() == Some(id))
}

fn mod_json_id(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("mod.json")).ok()?;
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    value["id"].as_str().map(str::to_owned)
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct Record {
    tag: String,
}

fn read_record(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(RECORD)).ok()?;
    serde_json::from_str::<Record>(&text)
        .ok()
        .map(|r| r.tag)
        .filter(|t| !t.is_empty())
}

fn write_record(dir: &Path, tag: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&Record { tag: tag.into() }).unwrap_or_default();
    std::fs::write(dir.join(RECORD), text).map_err(|e| e.to_string())
}

/// The client's release tag, when the launcher installed it and its files are still there.
fn installed_tag(e: &Entry, ws: &Path, game: &Path) -> Option<String> {
    let tag = read_record(&client_dir(ws, &e.id))?;
    let there = match e.client.how {
        How::Keystone => mod_place(game, &e.id).is_some(),
        How::Launcher | How::Overlay => client_dir(ws, &e.id)
            .read_dir()
            .is_ok_and(|mut d| d.any(|f| f.is_ok_and(|f| f.file_name() != RECORD))),
        How::Listed => false,
    };
    there.then_some(tag)
}

// --- Paths shown to the player --------------------------------------------------------------

/// The folders a shown path starts from, with what is shown instead: never the player's home
/// folder or name.
fn bases(ws: &Path, game: &Path) -> Vec<(PathBuf, String)> {
    let mut bases = vec![
        (game.to_path_buf(), "<game folder>".to_owned()),
        (ws.to_path_buf(), "<workspace>".to_owned()),
    ];
    if cfg!(windows) {
        bases.push((crate::brand::local_base(), "%LOCALAPPDATA%".into()));
        bases.push((crate::brand::roaming_base(), "%APPDATA%".into()));
    }
    if let Some(home) = crate::platform::home_folder() {
        let label = if cfg!(windows) { "%USERPROFILE%" } else { "~" };
        bases.push((home, label.into()));
    }
    bases.retain(|(base, _)| !base.as_os_str().is_empty());
    bases
}

/// `path` with the longest base it starts with replaced by its label, then scrubbed of any
/// private name left in it (report.rs).
pub(crate) fn shorten(path: &Path, bases: &[(PathBuf, String)], private: &[String]) -> String {
    let mut best: Option<(usize, String)> = None;
    for (base, label) in bases {
        let Ok(rest) = path.strip_prefix(base) else {
            continue;
        };
        let len = base.as_os_str().len();
        if best.as_ref().is_none_or(|(l, _)| len > *l) {
            let text = if rest.as_os_str().is_empty() {
                label.clone()
            } else {
                format!("{label}{}{}", std::path::MAIN_SEPARATOR, rest.display())
            };
            best = Some((len, text));
        }
    }
    let text = best.map_or_else(|| path.display().to_string(), |(_, t)| t);
    crate::report::scrub(&text, private)
}

/// A catalog log path (`{local}/larp/logs/x.log`) on this PC; None when its folder is not
/// known (no matching build) or the path leaves it.
fn expand(
    template: &str,
    local: &Path,
    roaming: &Path,
    mod_dir: Option<&Path>,
    build: Option<&Path>,
) -> Option<PathBuf> {
    let mut parts = template.split('/');
    let mut path = match parts.next()? {
        "{local}" => local.to_path_buf(),
        "{roaming}" => roaming.to_path_buf(),
        "{mod}" => mod_dir?.to_path_buf(),
        "{build}" => build?.to_path_buf(),
        _ => return None,
    };
    for part in parts {
        if part.is_empty() || part == "." || part == ".." || part.contains(['\\', ':']) {
            return None;
        }
        path.push(part);
    }
    Some(path)
}

// --- The tab --------------------------------------------------------------------------------

/// An installed build of the player's.
#[derive(Clone, Debug)]
pub(crate) struct Build {
    /// Its project key (launcher.rs `project_key`).
    pub key: String,
    pub repo: String,
    pub name: String,
    /// launch_profile.rs `runtime_of`.
    pub runtime: String,
    /// The folder of its program.
    pub folder: PathBuf,
    /// Its program.
    pub exe: PathBuf,
}

/// What the tab is made from.
pub(crate) struct Inputs<'a> {
    pub ws: &'a Path,
    pub game: &'a Path,
    pub keystone: bool,
    pub builds: &'a [Build],
    /// The builds (project keys) each Keystone client is on for (`Saved::mp_builds`).
    pub on: &'a BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct View {
    pub privacy: privacy::Privacy,
    pub checked: String,
    pub game_folder: bool,
    pub keystone: bool,
    pub projects: Vec<ProjectView>,
    pub hosting: Vec<Hosting>,
    pub setup: online::Setup,
    pub join: Option<online::JoinView>,
    /// Builds where two or more projects' client files sit in a mods folder.
    pub clashes: Vec<Clash>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Clash {
    pub repo: String,
    pub name: String,
    pub projects: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ProjectView {
    pub id: String,
    pub name: String,
    pub team: String,
    pub repo: Option<String>,
    pub url: String,
    pub license: String,
    pub kind: Kind,
    pub how: How,
    pub auto: Auto,
    pub runtimes: Vec<String>,
    pub builds: Vec<BuildView>,
    pub notes: Vec<String>,
    pub servers_page: Option<String>,
    pub installed: Option<String>,
    pub latest: Option<String>,
    pub update: bool,
    pub job: Job,
    pub server: Option<ServerView>,
    pub logs: Vec<LogView>,
    pub privacy: Vec<privacy::Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct BuildView {
    pub repo: String,
    pub name: String,
    pub runtime: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Job {
    Idle,
    Working { what: What, done: Option<f64> },
    Failed { error: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum What {
    Install,
    Update,
    Remove,
    Server,
}

#[derive(Debug, Serialize)]
pub(crate) struct ServerView {
    pub installed: bool,
    pub version: Option<String>,
    pub running: bool,
    pub ports: Vec<Port>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Hosting {
    pub id: String,
    pub name: String,
    pub ports: Vec<Port>,
    pub up: u64,
}

#[derive(Debug, Serialize)]
pub(crate) struct LogView {
    pub name: String,
    pub path: String,
    pub exists: bool,
    pub modified: Option<u64>,
}

fn url_of(e: &Entry) -> String {
    match (&e.repo, &e.site) {
        (Some(repo), _) => format!("https://github.com/{repo}"),
        (None, Some(site)) => site.clone(),
        (None, None) => String::new(),
    }
}

/// The project's logs, in the order the window numbers them (`mp_log`'s index): the ones it
/// documents, then the server's. None: its folder is not known on this PC.
pub(crate) fn logs_of(e: &Entry, i: &Inputs) -> Vec<(String, String, Option<PathBuf>)> {
    let mod_dir = mod_place(i.game, &e.id)
        .map(|(dir, _)| dir)
        .or_else(|| (!i.game.as_os_str().is_empty()).then(|| i.game.join("mods").join(&e.id)));
    let build = i
        .builds
        .iter()
        .find(|b| runs_on(e, &b.runtime))
        .map(|b| b.folder.as_path());
    let (local, roaming) = (crate::brand::local_base(), crate::brand::roaming_base());
    let mut logs: Vec<_> = e
        .logs
        .iter()
        .map(|l| {
            let path = expand(&l.path, &local, &roaming, mod_dir.as_deref(), build);
            (l.name.clone(), l.path.clone(), path)
        })
        .collect();
    if server_here(e).is_some() {
        let file = server_log(i.ws, &e.id);
        logs.push(("server".into(), String::new(), Some(file)));
    }
    logs
}

pub(crate) fn view(i: &Inputs, ctx: &online::Context, changed: Changed) -> View {
    let bases = bases(i.ws, i.game);
    let private = crate::report::private_text(i.ws, Vec::<String>::new());
    let running = running_servers();
    let mut stale = Vec::new();
    let projects = catalog()
        .projects
        .iter()
        .map(|e| {
            let builds = i
                .builds
                .iter()
                .filter(|b| runs_on(e, &b.runtime))
                .map(|b| BuildView {
                    repo: b.repo.clone(),
                    name: b.name.clone(),
                    runtime: b.runtime.clone(),
                    on: e.client.how == How::Keystone
                        && i.on.get(&e.id).is_some_and(|keys| keys.contains(&b.key)),
                })
                .collect();
            let installed = installed_tag(e, i.ws, i.game);
            let latest = e.repo.as_deref().and_then(|repo| {
                let (tag, fresh) = latest_kept(repo);
                if !fresh {
                    stale.push(repo.to_owned());
                }
                tag
            });
            let update = matches!((&installed, &latest), (Some(a), Some(b)) if a != b);
            let server = server_here(e).map(|s| {
                let version = server_tag(e, i.ws);
                ServerView {
                    installed: version.is_some(),
                    version,
                    running: running.iter().any(|(id, _)| id == &e.id),
                    ports: s.ports.clone(),
                }
            });
            let logs = logs_of(e, i)
                .into_iter()
                .map(|(name, template, path)| {
                    let meta = path.as_deref().and_then(|p| std::fs::metadata(p).ok());
                    LogView {
                        name,
                        path: path
                            .as_deref()
                            .map_or(template, |p| shorten(p, &bases, &private)),
                        exists: meta.is_some(),
                        modified: meta
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map(|d| d.as_secs()),
                    }
                })
                .collect();
            ProjectView {
                id: e.id.clone(),
                name: e.name.clone(),
                team: e.team.clone(),
                repo: e.repo.clone(),
                url: url_of(e),
                license: e.license.clone(),
                kind: e.kind,
                how: e.client.how,
                auto: e.auto,
                runtimes: e.runtimes.clone(),
                builds,
                notes: e.notes.clone(),
                servers_page: e.servers_page.clone(),
                installed,
                latest,
                update,
                job: job_of(&e.id),
                server,
                logs,
                privacy: privacy::items(e, ctx.allowed.get(&e.id).unwrap_or(&BTreeSet::new())),
            }
        })
        .collect();
    if !stale.is_empty() {
        read_latest(stale, changed.clone());
    }
    // The cheap network checks run once when the page first opens.
    online::check_start(ctx, false, changed);
    let hosting = running
        .into_iter()
        .filter_map(|(id, up)| {
            let e = entry(&id).ok()?;
            Some(Hosting {
                name: e.name.clone(),
                ports: e
                    .server
                    .as_ref()
                    .map(|s| s.ports.clone())
                    .unwrap_or_default(),
                id,
                up,
            })
        })
        .collect();
    View {
        privacy: privacy::view(ctx),
        checked: catalog().checked.clone(),
        game_folder: !i.game.as_os_str().is_empty() && i.game.is_dir(),
        keystone: i.keystone,
        projects,
        hosting,
        setup: online::setup_view(ctx),
        join: online::join_view(),
        clashes: clashes(i.builds),
    }
}

// --- Newest releases ------------------------------------------------------------------------

type Kept = BTreeMap<String, (Instant, Option<String>)>;

fn latest_store() -> &'static Mutex<Kept> {
    static STORE: Mutex<Kept> = Mutex::new(BTreeMap::new());
    &STORE
}

/// The tag kept for `repo`, and whether it is fresh.
fn latest_kept(repo: &str) -> (Option<String>, bool) {
    match latest_store().lock().unwrap().get(repo) {
        Some((at, tag)) => (tag.clone(), at.elapsed() < LATEST_KEPT),
        None => (None, false),
    }
}

/// Reads the newest release of each repo in one background thread (one at a time).
fn read_latest(repos: Vec<String>, changed: Changed) {
    static READING: Mutex<bool> = Mutex::new(false);
    if cfg!(test) {
        return;
    }
    {
        let mut reading = READING.lock().unwrap();
        if *reading {
            return;
        }
        *reading = true;
    }
    std::thread::spawn(move || {
        for repo in repos {
            // An error keeps what was known, and is asked again after LATEST_KEPT.
            let tag = match crate::release::latest(&repo) {
                Ok(release) => release.map(|r| r.tag),
                Err(_) => latest_kept(&repo).0,
            };
            latest_store()
                .lock()
                .unwrap()
                .insert(repo, (Instant::now(), tag));
        }
        *READING.lock().unwrap() = false;
        changed();
    });
}

// --- Jobs -----------------------------------------------------------------------------------

fn jobs() -> &'static Mutex<BTreeMap<String, Job>> {
    static JOBS: Mutex<BTreeMap<String, Job>> = Mutex::new(BTreeMap::new());
    &JOBS
}

fn job_of(id: &str) -> Job {
    jobs().lock().unwrap().get(id).cloned().unwrap_or(Job::Idle)
}

fn begin(id: &str, what: What) -> Result<(), String> {
    let mut jobs = jobs().lock().unwrap();
    if matches!(jobs.get(id), Some(Job::Working { .. })) {
        return Err(msg_str!("Wait for this project's current job to end.").into());
    }
    jobs.insert(id.to_owned(), Job::Working { what, done: None });
    Ok(())
}

fn end(id: &str, result: Result<(), String>) {
    let job = match result {
        Ok(()) => Job::Idle,
        Err(error) => Job::Failed { error },
    };
    jobs().lock().unwrap().insert(id.to_owned(), job);
}

/// Runs `work` as the project's job in the background; the window hears when it ends.
fn in_background(
    id: &str,
    what: What,
    changed: Changed,
    work: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    begin(id, what)?;
    let id = id.to_owned();
    std::thread::spawn(move || {
        let result = work();
        end(&id, result);
        changed();
    });
    Ok(())
}

// --- Downloads ------------------------------------------------------------------------------

/// The release files matching each pattern, in order, each once.
fn pick<'a>(
    patterns: &[String],
    assets: &'a [crate::release::Asset],
) -> Result<Vec<&'a crate::release::Asset>, String> {
    let mut chosen: Vec<&crate::release::Asset> = Vec::new();
    for pattern in patterns {
        let re = regex::Regex::new(pattern)
            .map_err(|_| format!("the list's file pattern {pattern} is not valid"))?;
        let asset = assets
            .iter()
            .find(|a| re.is_match(&a.name))
            .ok_or_else(|| format!("its release has no file matching {pattern}"))?;
        if !chosen.iter().any(|c| c.name == asset.name) {
            chosen.push(asset);
        }
    }
    if chosen.is_empty() {
        return Err("the list names no file to download".into());
    }
    Ok(chosen)
}

/// A published SHA-256 list: `<hex>  <name>` or `<hex> *<name>` per line, other lines left out.
pub(crate) fn parse_sums(text: &str) -> BTreeMap<String, String> {
    let mut sums = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        let Some(hex) = line.split_whitespace().next() else {
            continue;
        };
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let name = line[hex.len()..].trim_start();
        if !line[hex.len()..].starts_with(char::is_whitespace) {
            continue;
        }
        let name = name.strip_prefix('*').unwrap_or(name);
        let name = name.strip_prefix("./").unwrap_or(name).trim_end();
        if !name.is_empty() {
            sums.insert(name.to_owned(), hex.to_ascii_lowercase());
        }
    }
    sums
}

/// A release file's name as a file in the downloads folder: never a path.
fn file_name(name: &str) -> Result<&str, String> {
    let ok = !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':'])
        && Path::new(name).file_name().is_some_and(|n| n == name);
    ok.then_some(name)
        .ok_or_else(|| format!("{name} is not a plain file name"))
}

/// Downloads `chosen` from the project's GitHub release into `dir` and checks each against the
/// SHA-256 lists named `sums` (published in the same release), when there are any: a file
/// missing from them or with another checksum is refused.
fn fetch(
    chosen: &[&crate::release::Asset],
    sums: &[String],
    release: &crate::release::Release,
    dir: &Path,
) -> Result<Vec<PathBuf>, String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut listed: Option<BTreeMap<String, String>> = None;
    for name in sums {
        let asset = release
            .assets
            .iter()
            .find(|a| &a.name == name)
            .ok_or_else(|| format!("its release {} has no {name}", release.tag))?;
        let path = dir.join(file_name(&asset.name)?);
        crate::release::download(asset, &path, &|_| {})?;
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        listed
            .get_or_insert_with(BTreeMap::new)
            .extend(parse_sums(&text));
    }
    let mut files = Vec::new();
    for asset in chosen {
        let path = dir.join(file_name(&asset.name)?);
        crate::release::download(asset, &path, &|_| {})?;
        if let Some(listed) = &listed {
            let file = asset.name.as_str();
            let expected = listed.get(file).or_else(|| {
                listed
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(file))
                    .map(|(_, h)| h)
            });
            let Some(expected) = expected else {
                let _ = std::fs::remove_file(&path);
                return Err(msg!(
                    "{file} is not in the project's published SHA-256 list, so it was not installed."
                ));
            };
            let actual = crate::keystone::sha256_file(&path).map_err(|e| e.to_string())?;
            if !actual.eq_ignore_ascii_case(expected) {
                let _ = std::fs::remove_file(&path);
                return Err(msg!(
                    "{file} does not match the project's published SHA-256 checksum, so it was not installed."
                ));
            }
        }
        files.push(path);
    }
    Ok(files)
}

// --- Unpacking ------------------------------------------------------------------------------

/// Takes a ZIP's files into `to`: names that leave the folder and links are refused.
fn unzip(zip: &Path, to: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut total = 0u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let archive_name = zip.file_name().unwrap_or_default().to_string_lossy();
        if entry.is_symlink() {
            return Err(format!("{archive_name} holds a link, which is not taken"));
        }
        let name = entry
            .enclosed_name()
            .ok_or_else(|| format!("{archive_name} holds a path that leaves its folder"))?;
        let path = to.join(&name);
        if entry.is_dir() {
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            continue;
        }
        total += entry.size();
        if entry.size() > FILE_LIMIT || total > TOTAL_LIMIT {
            return Err(format!("{} in {archive_name} is too large", name.display()));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry.take(FILE_LIMIT), &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A `.tar.gz` through the system's `tar` (bsdtar on Windows 10 and later, macOS; GNU tar on
/// Linux), which refuses names that leave the folder. Links are left out when the files move on.
fn untar(file: &Path, to: &Path) -> Result<(), String> {
    let mut c = Command::new("tar");
    c.arg("-xzf").arg(file).arg("-C").arg(to);
    crate::hide_window(&mut c);
    let status = c
        .status()
        .map_err(|error| format!("could not start tar: {error}"))?;
    if !status.success() {
        return Err(format!("tar could not unpack {}", file.display()));
    }
    Ok(())
}

/// A folder holding only one folder (the archive's top folder) gives that folder's contents,
/// unless the catalog names that folder in `keep`.
fn flatten(dir: &Path, keep: &[String]) -> PathBuf {
    let entries: Vec<_> = std::fs::read_dir(dir)
        .map(|d| d.flatten().collect())
        .unwrap_or_default();
    if let [only] = entries.as_slice() {
        let name = only.file_name().to_string_lossy().into_owned();
        let kept = keep
            .iter()
            .any(|k| k.trim_end_matches('/').eq_ignore_ascii_case(&name));
        if only.file_type().is_ok_and(|t| t.is_dir()) && !kept {
            return only.path();
        }
    }
    dir.to_path_buf()
}

/// Every file under `dir` (links left out), with its `/`-separated path below `dir`.
fn files_under(dir: &Path) -> Vec<(String, PathBuf)> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if kind.is_dir() {
                walk(&entry.path(), &rel, out);
            } else if kind.is_file() {
                out.push((rel, entry.path()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out);
    out.sort();
    out
}

/// Whether the catalog's `files` take `rel`: all when it names none.
pub(crate) fn wanted(rel: &str, files: &[String]) -> bool {
    files.is_empty()
        || files.iter().any(|f| {
            if f.ends_with('/') {
                rel.len() > f.len() && rel[..f.len()].eq_ignore_ascii_case(f)
            } else {
                rel.eq_ignore_ascii_case(f)
            }
        })
}

/// Lays the downloads out in `staging`: archives unpacked (their top folder dropped), other
/// files as they are; then only the files the catalog takes.
fn stage(downloads: &[PathBuf], staging: &Path, files: &[String]) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(staging);
    std::fs::create_dir_all(staging).map_err(|e| e.to_string())?;
    let unpacked = staging.with_extension("unpack");
    for file in downloads {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let archive = name.ends_with(".zip") || name.ends_with(".tar.gz") || name.ends_with(".tgz");
        if !archive {
            std::fs::copy(file, staging.join(file.file_name().unwrap_or_default()))
                .map_err(|e| e.to_string())?;
            continue;
        }
        let _ = std::fs::remove_dir_all(&unpacked);
        std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
        if name.ends_with(".zip") {
            unzip(file, &unpacked)?;
        } else {
            untar(file, &unpacked)?;
        }
        let top = flatten(&unpacked, files);
        copy_tree(&top, staging, &[])?;
        let _ = std::fs::remove_dir_all(&unpacked);
    }
    if !files.is_empty() {
        for (rel, path) in files_under(staging) {
            if !wanted(&rel, files) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    Ok(())
}

/// Copies every file under `from` into `to` (over files already there), but `skip`.
fn copy_tree(from: &Path, to: &Path, skip: &[&str]) -> Result<Vec<String>, String> {
    let mut copied = Vec::new();
    for (rel, path) in files_under(from) {
        if skip.contains(&rel.as_str()) {
            continue;
        }
        let dest = to.join(&rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&path, &dest).map_err(|e| format!("{rel}: {e}"))?;
        copied.push(rel);
    }
    Ok(copied)
}

/// A release tag as semver for `mod.json` (`v1.1.0` 1.1.0, `p11.200` 11.200.0,
/// `v0.3.5-beta.8` 0.3.5-beta.8); 0.0.0 when it has no number.
pub(crate) fn semver_of(tag: &str) -> String {
    let t = tag.trim_start_matches(|c: char| !c.is_ascii_digit());
    let (core, rest) = match t.find(['-', '+']) {
        Some(at) => t.split_at(at),
        None => (t, ""),
    };
    let mut parts: Vec<u64> = core
        .split('.')
        .map_while(|p| p.parse().ok())
        .take(3)
        .collect();
    if parts.is_empty() {
        return "0.0.0".into();
    }
    parts.resize(3, 0);
    let mut v = format!("{}.{}.{}", parts[0], parts[1], parts[2]);
    if let Some(pre) = rest.strip_prefix('-') {
        let pre = pre.split('+').next().unwrap_or_default();
        let ok = !pre.is_empty()
            && pre.split('.').all(|id| {
                !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            });
        if ok {
            v.push('-');
            v.push_str(&pre.to_ascii_lowercase());
        }
    }
    v
}

/// The `mod.json` written for a Keystone client (Keystone's mod-json.md, spec 1).
pub(crate) fn mod_json(e: &Entry, tag: &str) -> Value {
    json!({
        "spec": 1,
        "id": e.id,
        "name": e.name,
        "version": semver_of(tag),
        "description": format!("The {} multiplayer client, release {tag}, installed by VILauncher.", e.name),
        "authors": [if e.team.is_empty() { e.name.clone() } else { e.team.clone() }],
        "license": e.license,
        "kind": "plugin",
        "framework": { "id": "native" },
        "entry": e.client.entry,
        "builds": ["*"],
        "conflicts": other_keystone_clients(&e.id),
        "source": url_of(e),
    })
}

/// A Keystone client into its mod folder: the one it has (on or off), else off in
/// `mods\.disabled\<id>`, so it loads only once the player turns it on for a build.
fn place_keystone(e: &Entry, staging: &Path, game: &Path, tag: &str) -> Result<(), String> {
    let mods = crate::keystone::mods_folder(game)?;
    let entry = e
        .client
        .entry
        .as_deref()
        .ok_or("the list names no file for Keystone to load")?;
    let target = match mod_place(game, &e.id) {
        Some((dir, _)) => dir,
        None => {
            if [mods.join(&e.id), mods.join(".disabled").join(&e.id)]
                .iter()
                .any(|d| d.exists())
            {
                return Err(msg!(
                    "The mods folder already has a folder named {id} that the launcher did not make. Move it away, then install again.",
                    id = e.id
                ));
            }
            mods.join(".disabled").join(&e.id)
        }
    };
    if !staging.join(entry).is_file() {
        return Err(format!("its download has no {entry}"));
    }
    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    copy_tree(staging, &target, &["mod.json"])?;
    let text = serde_json::to_string_pretty(&mod_json(e, tag)).unwrap_or_default();
    std::fs::write(target.join("mod.json"), text).map_err(|e| e.to_string())
}

/// Installs or updates the client in the background; the window follows its job.
pub(crate) fn install(
    id: &str,
    ws: PathBuf,
    game: PathBuf,
    changed: Changed,
) -> Result<(), String> {
    let e = entry(id)?;
    if e.client.how == How::Listed || e.repo.is_none() {
        return Err(msg!(
            "The launcher can't install {name}: see its page for how to get it.",
            name = e.name
        ));
    }
    if e.client.how == How::Keystone {
        if !KEYSTONE_CLIENTS {
            return Err(msg_str!("Not available yet.").into());
        }
        crate::keystone::mods_folder(&game)?;
    }
    // The server runs from the client's files: they can't be replaced under it.
    if e.server.as_ref().is_some_and(ServerSpec::comes_with_client) && is_running(id) {
        return Err(msg_str!("Stop the server first.").into());
    }
    let what = if installed_tag(e, &ws, &game).is_some() {
        What::Update
    } else {
        What::Install
    };
    in_background(id, what, changed, move || install_now(e, &ws, &game))
}

fn install_now(e: &Entry, ws: &Path, game: &Path) -> Result<(), String> {
    let failed = |error: String| msg!("Could not install {name}: {error}", name = e.name);
    // The catalog fails soft: a release without a file it knows sends the player to the page.
    let not_found = || {
        msg!(
            "The launcher could not find {name}'s download in its newest release. Open its release page to get it.",
            name = e.name
        )
    };
    let repo = e.repo.as_deref().unwrap_or_default();
    let release = crate::release::latest(repo)
        .map_err(failed)?
        .ok_or_else(not_found)?;
    let chosen = pick(&e.client.assets, &release.assets).map_err(|_| not_found())?;
    let downloads = ws.join("downloads").join("multiplayer").join(&e.id);
    let files = fetch(&chosen, &names(&e.checksums), &release, &downloads).map_err(failed)?;
    let staging = home(ws, &e.id).join("staging");
    let result = stage(&files, &staging, &e.client.files).and_then(|()| match e.client.how {
        How::Keystone => place_keystone(e, &staging, game, &release.tag),
        _ => copy_tree(&staging, &client_dir(ws, &e.id), &[RECORD]).map(|_| ()),
    });
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(staging.with_extension("unpack"));
    let _ = std::fs::remove_dir_all(&downloads);
    result.map_err(failed)?;
    write_record(&client_dir(ws, &e.id), &release.tag).map_err(failed)
}

/// The first file named `name` (any case) under `dir`, at most four folders down.
fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut level = vec![dir.to_path_buf()];
    for _ in 0..5 {
        let mut next = Vec::new();
        for d in level {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            let mut entries: Vec<_> = entries.flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_file()
                    && entry
                        .file_name()
                        .to_string_lossy()
                        .eq_ignore_ascii_case(name)
                {
                    return Some(entry.path());
                }
                if kind.is_dir() {
                    next.push(entry.path());
                }
            }
        }
        level = next;
    }
    None
}

// --- Open -----------------------------------------------------------------------------------

fn windows_only() -> Result<(), String> {
    if cfg!(windows) {
        Ok(())
    } else {
        Err(msg_str!("This project's client runs on Windows only.").into())
    }
}

fn start_program(program: &Path, cwd: &Path) -> Result<(), String> {
    let mut c = Command::new(program);
    c.current_dir(cwd).stdin(Stdio::null());
    crate::platform::outlive_console(&mut c);
    c.spawn().map(|_| ()).map_err(|error| {
        let program = program.file_name().unwrap_or_default().to_string_lossy();
        msg!("Could not start {program}: {error}")
    })
}

/// A launcher client: starts its own program (its launcher or setup) from its folder.
pub(crate) fn open_client(e: &Entry, ws: &Path) -> Result<(), String> {
    windows_only()?;
    let dir = client_dir(ws, &e.id);
    let name = e.client.program.as_deref().unwrap_or_default();
    let program = find_file(&dir, name)
        .filter(|_| read_record(&dir).is_some())
        .ok_or_else(|| String::from(msg_str!("Install the client first.")))?;
    let cwd = program.parent().unwrap_or(&dir).to_path_buf();
    start_program(&program, &cwd)
}

/// The list of files an overlay client put in a build's folder, by build:
/// `<home>\placed\<key>.txt` (its tag, the folder, then one file per line).
fn placed_list(ws: &Path, id: &str, key: &str) -> PathBuf {
    let safe: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    home(ws, id).join("placed").join(format!("{safe}.txt"))
}

fn read_placed(file: &Path) -> Option<(String, PathBuf, Vec<String>)> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut lines = text.lines();
    let tag = lines.next()?.to_owned();
    let folder = PathBuf::from(lines.next()?);
    Some((tag, folder, lines.map(str::to_owned).collect()))
}

/// An overlay client (4PlayersCoop): its files go into the build's folder the first time (and
/// after an update), never over a file of the build's own, then its program starts there.
pub(crate) fn open_overlay(e: &Entry, ws: &Path, build: &Build) -> Result<(), String> {
    windows_only()?;
    let dir = client_dir(ws, &e.id);
    let tag =
        read_record(&dir).ok_or_else(|| String::from(msg_str!("Install the client first.")))?;
    let list = placed_list(ws, &e.id, &build.key);
    let before = read_placed(&list);
    if before
        .as_ref()
        .is_none_or(|(t, f, _)| *t != tag || *f != build.folder)
    {
        let ours: BTreeSet<String> = before
            .as_ref()
            .filter(|(_, f, _)| *f == build.folder)
            .map(|(_, _, files)| files.iter().cloned().collect())
            .unwrap_or_default();
        for (rel, _) in files_under(&dir) {
            if rel != RECORD && !ours.contains(&rel) && build.folder.join(&rel).exists() {
                return Err(msg!(
                    "{rel} is already in the build's folder, so the client's files were not copied there."
                ));
            }
        }
        let copied = copy_tree(&dir, &build.folder, &[RECORD])?;
        if let Some(parent) = list.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut text = format!("{tag}\n{}\n", build.folder.display());
        for rel in copied {
            text.push_str(&rel);
            text.push('\n');
        }
        std::fs::write(&list, text).map_err(|e| e.to_string())?;
    }
    let name = e.client.program.as_deref().unwrap_or_default();
    let program = build.folder.join(name);
    if !program.is_file() {
        return Err(msg!("The build's folder has no {name}."));
    }
    start_program(&program, &build.folder)
}

// --- Servers --------------------------------------------------------------------------------

struct Running {
    child: Child,
    at: Instant,
}

fn server_map() -> &'static Mutex<BTreeMap<String, Running>> {
    static SERVERS: Mutex<BTreeMap<String, Running>> = Mutex::new(BTreeMap::new());
    &SERVERS
}

/// The servers still running, with the seconds since each started.
fn running_servers() -> Vec<(String, u64)> {
    let mut servers = server_map().lock().unwrap();
    servers.retain(|_, r| matches!(r.child.try_wait(), Ok(None)));
    servers
        .iter()
        .map(|(id, r)| (id.clone(), r.at.elapsed().as_secs()))
        .collect()
}

fn is_running(id: &str) -> bool {
    running_servers().iter().any(|(i, _)| i == id)
}

/// Downloads the server for this system in the background.
pub(crate) fn server_install(id: &str, ws: PathBuf, changed: Changed) -> Result<(), String> {
    let e = entry(id)?;
    let spec = server_here(e)
        .ok_or_else(|| String::from(msg_str!("This project has no server for this system.")))?;
    if is_running(id) {
        return Err(msg_str!("Stop the server first.").into());
    }
    if spec.comes_with_client() {
        // Nothing to download: the client's own download has the server.
        return match server_tag(e, &ws) {
            Some(_) => Ok(()),
            None => Err(msg!("Install {name} first.", name = e.name)),
        };
    }
    let repo = e.repo.clone().unwrap_or_default();
    in_background(id, What::Server, changed, move || {
        let failed = |error: String| {
            msg!(
                "Could not download the {name} server: {error}",
                name = e.name
            )
        };
        let pattern = vec![spec.assets[std::env::consts::OS].clone()];
        // The newest release with a server for this system: some publish it only now and then.
        let mut releases: Vec<crate::release::Release> = crate::release::latest(&repo)
            .map_err(failed)?
            .into_iter()
            .collect();
        if releases.iter().all(|r| pick(&pattern, &r.assets).is_err()) {
            releases = crate::release::recent(&repo).map_err(failed)?;
        }
        let release = releases
            .iter()
            .find(|r| pick(&pattern, &r.assets).is_ok())
            .ok_or_else(|| {
                msg!(
                    "The launcher could not find the {name} server in its recent releases. Open its release page to get it.",
                    name = e.name
                )
            })?;
        let chosen = pick(&pattern, &release.assets).map_err(failed)?;
        let downloads = ws
            .join("downloads")
            .join("multiplayer")
            .join(format!("{}-server", e.id));
        let files = fetch(&chosen, &names(&spec.checksums), release, &downloads).map_err(failed)?;
        let staging = home(&ws, &e.id).join("server-staging");
        let dir = server_dir(&ws, &e.id);
        let result =
            stage(&files, &staging, &[]).and_then(|()| copy_tree(&staging, &dir, &[RECORD]));
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_dir_all(staging.with_extension("unpack"));
        let _ = std::fs::remove_dir_all(&downloads);
        result.map_err(failed)?;
        write_record(&dir, &release.tag).map_err(failed)
    })
}

/// Starts the downloaded server with the catalog's arguments, its output in its log.
pub(crate) fn server_start(id: &str, ws: &Path) -> Result<(), String> {
    let e = entry(id)?;
    let spec = server_here(e)
        .ok_or_else(|| String::from(msg_str!("This project has no server for this system.")))?;
    if is_running(id) {
        return Ok(());
    }
    let dir = server_home(e, ws);
    if server_tag(e, ws).is_none() {
        return Err(if spec.comes_with_client() {
            msg!("Install {name} first.", name = e.name)
        } else {
            msg_str!("Download the server first.").into()
        });
    }
    let name = spec
        .program
        .get(std::env::consts::OS)
        .map(String::as_str)
        .unwrap_or_default();
    let program =
        find_file(&dir, name).ok_or_else(|| msg!("The server download has no {name}."))?;
    crate::platform::make_executable(&program);
    let cwd = program.parent().unwrap_or(&dir).to_path_buf();
    // A config the arguments name comes from its example the first time (VI-MP's server.cfg).
    for arg in &spec.args {
        let file = cwd.join(arg);
        let example = cwd.join(format!("{arg}.example"));
        if arg.ends_with(".cfg") && !file.exists() && example.is_file() {
            let _ = std::fs::copy(&example, &file);
        }
    }
    let log = server_log(ws, id);
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let out = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    if !spec.setup.is_empty() {
        run_server_setup(&program, &spec.setup, &cwd, &out);
    }
    // After the setup: it may write a config of its own.
    keep_server_private(spec, &cwd)
        .map_err(|error| msg!("Could not keep the server private: {error}"))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut c = Command::new(&program);
    c.args(&spec.args)
        // Plain text in the server log the window shows (servers using tracing honour it).
        .env("NO_COLOR", "1")
        .current_dir(&cwd)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    crate::platform::own_process_group(&mut c);
    let child = c
        .spawn()
        .map_err(|error| msg!("Could not start the server: {error}"))?;
    server_map().lock().unwrap().insert(
        id.to_owned(),
        Running {
            child,
            at: Instant::now(),
        },
    );
    Ok(())
}

/// The server program's own setup (`spec.setup`), its output at the top of the server log.
/// Stopped after two minutes; a failure is logged, never fatal.
fn run_server_setup(program: &Path, args: &[String], cwd: &Path, log: &std::fs::File) {
    let (Ok(out), Ok(err)) = (log.try_clone(), log.try_clone()) else {
        return;
    };
    let mut c = Command::new(program);
    c.args(args)
        .env("NO_COLOR", "1")
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    crate::platform::own_process_group(&mut c);
    let Ok(mut child) = c.spawn() else {
        return;
    };
    let until = Instant::now() + Duration::from_secs(120);
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) if Instant::now() > until => {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

pub(crate) fn server_stop(id: &str) {
    let Some(mut running) = server_map().lock().unwrap().remove(id) else {
        return;
    };
    crate::platform::stop_tree(running.child.id());
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        if matches!(running.child.try_wait(), Ok(None)) {
            let _ = running.child.kill();
        }
        let _ = running.child.wait();
    });
}

/// The project's job as the view shows it (the command line follows it).
pub(crate) fn job_state(id: &str) -> Job {
    job_of(id)
}

/// Whether the launcher's server for `id` still runs.
pub(crate) fn server_running(id: &str) -> bool {
    is_running(id)
}

/// Stops the server and waits for it to end (up to `wait`, then it is killed): the command
/// line exits right after, so nothing may be left to a background thread.
pub(crate) fn server_stop_wait(id: &str, wait: Duration) {
    let Some(mut running) = server_map().lock().unwrap().remove(id) else {
        return;
    };
    crate::platform::stop_tree(running.child.id());
    let start = Instant::now();
    while start.elapsed() < wait && matches!(running.child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(200));
    }
    if matches!(running.child.try_wait(), Ok(None)) {
        let _ = running.child.kill();
    }
    let _ = running.child.wait();
}

/// Stops every server the launcher started (the launcher is closing).
pub(crate) fn stop_all() {
    let all = std::mem::take(&mut *server_map().lock().unwrap());
    for (_, mut running) in all {
        crate::platform::stop_tree(running.child.id());
        let _ = running.child.kill();
    }
}

// --- Remove ---------------------------------------------------------------------------------

/// Takes out the client's files (the mod folder whose `mod.json` is this project's, the files
/// an overlay put in build folders) and `<workspace>\multiplayer\<id>\`, after its server
/// stopped. Keystone's `disable` ran first when Keystone is there.
pub(crate) fn remove(e: &Entry, ws: &Path, game: &Path) -> Result<(), String> {
    begin(&e.id, What::Remove)?;
    let result = remove_now(e, ws, game);
    end(&e.id, result.clone());
    result
}

fn remove_now(e: &Entry, ws: &Path, game: &Path) -> Result<(), String> {
    server_stop(&e.id);
    let failed = |error: String| msg!("Could not remove {name}: {error}", name = e.name);
    while let Some((dir, _)) = mod_place(game, &e.id).filter(|_| KEYSTONE_CLIENTS) {
        std::fs::remove_dir_all(&dir).map_err(|err| failed(err.to_string()))?;
    }
    let placed = home(ws, &e.id).join("placed");
    for entry in std::fs::read_dir(&placed).into_iter().flatten().flatten() {
        let Some((_, folder, files)) = read_placed(&entry.path()) else {
            continue;
        };
        for rel in files {
            let inside = !rel.is_empty()
                && rel
                    .split('/')
                    .all(|p| !p.is_empty() && p != "." && p != "..")
                && !rel.contains(['\\', ':']);
            if inside {
                let _ = std::fs::remove_file(folder.join(&rel));
            }
        }
    }
    let dir = home(ws, &e.id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|err| failed(err.to_string()))?;
    }
    let _ = std::fs::remove_file(server_log(ws, &e.id));
    Ok(())
}

/// The log at `index` in [`logs_of`]: a file or a folder that exists.
pub(crate) fn log_at(e: &Entry, i: &Inputs, index: usize) -> Result<PathBuf, String> {
    logs_of(e, i)
        .into_iter()
        .nth(index)
        .and_then(|(_, _, path)| path)
        .filter(|path| path.exists())
        .ok_or_else(|| msg_str!("There is no log there yet.").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplayer_servers_are_kept_private_before_each_start() {
        let text = "# v\n#   public -> listed\nvisibility public\nsv_whitelist false\n";
        let (out, changed) = set_config_line(text, "visibility", "private");
        assert!(changed);
        assert!(out.contains("\nvisibility private\n"));
        assert!(out.contains("#   public -> listed"));
        assert!(!set_config_line(&out, "visibility", "private").1);
        // A commented line is not the setting: the line is added.
        let (out, _) = set_config_line("#set sv_master 0\n", "set sv_master", "0");
        assert_eq!(out, "#set sv_master 0\nset sv_master 0\n");
        // `set sv_masterUrl` is another key.
        let (out, _) = set_config_line("set sv_masterUrl \"x\"\n", "set sv_master", "0");
        assert!(out.ends_with("set sv_master 0\n") && out.contains("sv_masterUrl"));
        // AmericasM's shipped server.cfg says `visibility public`: made from its example, then set.
        let dir = scratch("private-cfg");
        std::fs::write(dir.join("server.example.cfg"), text).unwrap();
        let e = entry("vonsek.americasm").unwrap();
        let spec = e.server.as_ref().unwrap();
        keep_server_private(spec, &dir).unwrap();
        let cfg = std::fs::read_to_string(dir.join("server.cfg")).unwrap();
        assert!(cfg.contains("\nvisibility private\n") && !cfg.contains("\nvisibility public"));
        // Each server that can list itself is kept off its list.
        for id in ["vonsek.americasm", "vi-mp.vi-mp"] {
            let spec = entry(id).unwrap().server.as_ref().unwrap();
            assert!(!spec.private.is_empty(), "{id}");
        }
        let fastermp = entry("traidy2222.fastermp")
            .unwrap()
            .server
            .as_ref()
            .unwrap();
        assert!(fastermp.args.iter().any(|a| a == "--no-open-port"));
        // Its own setup first (server.toml, admins.txt, default resources such as chat).
        assert_eq!(fastermp.setup, ["init"]);
    }

    fn scratch(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let root = std::env::temp_dir().join(format!(
            "vilauncher-mp-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    const NOTES: &[&str] = &[
        "account",
        "closed-source",
        "source-lags",
        "preview",
        "self-updates",
        "steam-presence",
        "game-addresses",
        "firewall",
        "exact-runtime",
        "needs-other-mod",
        "closed-relay",
        "noncommercial",
    ];
    const RUNTIMES: &[&str] = &["*", "cnf-larp", "vodka", "victory", "revictory", "darner"];

    #[test]
    fn multiplayer_catalog_parses_and_every_project_is_sound() {
        let c = catalog();
        assert!(!c.checked.is_empty() && c.projects.len() >= 5);
        let mut ids = BTreeSet::new();
        for e in &c.projects {
            assert!(ids.insert(e.id.clone()), "{} twice", e.id);
            assert!(crate::keystone::is_id(&e.id), "{}", e.id);
            // Keystone's own rule: <author>.<name>, lowercase a-z 0-9 -, one dot.
            let parts: Vec<&str> = e.id.split('.').collect();
            assert!(
                parts.len() == 2
                    && parts.iter().all(|p| !p.is_empty()
                        && p.chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')),
                "{}",
                e.id
            );
            assert!(!e.name.is_empty() && !e.license.is_empty(), "{}", e.id);
            assert!(!url_of(e).is_empty(), "{}", e.id);
            assert!(!e.runtimes.is_empty(), "{}", e.id);
            for r in &e.runtimes {
                assert!(RUNTIMES.contains(&r.as_str()), "{}: runtime {r}", e.id);
            }
            for n in &e.notes {
                assert!(NOTES.contains(&n.as_str()), "{}: note {n}", e.id);
            }
            for l in &e.logs {
                assert!(["client", "launcher", "server"].contains(&l.name.as_str()));
                let p = expand(
                    &l.path,
                    Path::new("L"),
                    Path::new("R"),
                    Some(Path::new("M")),
                    Some(Path::new("B")),
                );
                assert!(p.is_some(), "{}: log {}", e.id, l.path);
            }
            for p in &e.client.assets {
                regex::Regex::new(p).unwrap();
            }
            match e.client.how {
                How::Keystone => {
                    assert!(
                        e.client.entry.is_some() && !e.client.assets.is_empty(),
                        "{}",
                        e.id
                    )
                }
                How::Launcher | How::Overlay => {
                    assert!(
                        e.client.program.is_some() && !e.client.assets.is_empty(),
                        "{}",
                        e.id
                    )
                }
                How::Listed => {}
            }
            assert!(e.repo.is_some() || e.client.how == How::Listed, "{}", e.id);
            if let Some(l) = &e.list {
                assert!(l.url.starts_with("https://"), "{}", e.id);
            }
            assert!(e.join.is_none() || e.list.is_some(), "{}", e.id);
            if let Some(s) = &e.server {
                if s.comes_with_client() {
                    // No download of its own: it runs from the client's folder.
                    assert!(s.assets.is_empty(), "{}: from client, with assets", e.id);
                    assert!(!s.program.is_empty(), "{}: from client, no program", e.id);
                    assert_ne!(e.client.how, How::Keystone, "{}", e.id);
                }
                for (os, p) in &s.assets {
                    assert!(["windows", "linux", "macos"].contains(&os.as_str()));
                    regex::Regex::new(p).unwrap();
                    assert!(s.program.contains_key(os), "{}: no {os} program", e.id);
                }
                for port in &s.ports {
                    assert!(["udp", "tcp"].contains(&port.proto.as_str()));
                }
            }
        }
    }

    #[test]
    fn multiplayer_runtimes_match_builds() {
        let fastermp = entry("traidy2222.fastermp").unwrap();
        assert!(runs_on(fastermp, "vodka") && runs_on(fastermp, "revictory"));
        assert!(!runs_on(fastermp, "darner"));
        let menyoo = entry("joeplenty.menyoo-dx12").unwrap();
        assert!(runs_on(menyoo, "darner") && runs_on(menyoo, "victory"));
        let coop = entry("vyksav.4playerscoop").unwrap();
        assert!(runs_on(coop, "VODKA") && !runs_on(coop, "cnf-larp"));
        assert!(entry("nobody.nothing").is_err());
    }

    #[test]
    fn multiplayer_server_from_the_client_runs_from_its_folder() {
        let e = entry("vi-mp.vi-mp").unwrap();
        let s = e.server.as_ref().unwrap();
        assert!(s.comes_with_client());
        assert_eq!(
            s.args,
            ["--bind", "0.0.0.0:7788", "--cfg", "server/server.cfg"]
        );
        assert_eq!(server_here(e).is_some(), cfg!(windows));
        let ws = std::env::temp_dir().join(format!("vil-mp-from-client-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ws);
        // No client: no server, and nothing to download for it.
        assert_eq!(server_tag(e, &ws), None);
        assert_eq!(server_home(e, &ws), client_dir(&ws, &e.id));
        if cfg!(windows) {
            let error = server_install(&e.id, ws.clone(), Arc::new(|| {})).unwrap_err();
            assert_eq!(error, "Install VI-MP first.");
            assert_eq!(
                server_start(&e.id, &ws).unwrap_err(),
                "Install VI-MP first."
            );
        }
        // The client as v0.3.4's zip leaves it (top folder dropped): the server is there.
        let client = client_dir(&ws, &e.id);
        std::fs::create_dir_all(client.join("server").join("resources")).unwrap();
        std::fs::write(client.join("vimp.exe"), b"").unwrap();
        std::fs::write(client.join("server").join("server.cfg"), b"").unwrap();
        write_record(&client, "v0.3.4").unwrap();
        // A client without the server's program has no server.
        if cfg!(windows) {
            assert_eq!(server_tag(e, &ws), None);
        }
        std::fs::write(client.join("vimp-server.exe"), b"").unwrap();
        if cfg!(windows) {
            assert_eq!(server_tag(e, &ws).as_deref(), Some("v0.3.4"));
            // Installed with the client: the install is done at once, nothing downloaded. (The
            // job list is shared with tests running beside this one, so it is not checked here.)
            server_install(&e.id, ws.clone(), Arc::new(|| {})).unwrap();
            assert!(!server_dir(&ws, &e.id).exists());
        }
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn multiplayer_checksum_lists_are_read() {
        let a = "ab".repeat(32);
        let b = "CD".repeat(32);
        let text = format!(
            "\u{feff}{a}  sixm.dll\n{b} *sixm_host.dll\nFiles in the zip (x/):\n{a}  ./base save/README.md\nnot-hex  x\n{a}x  y\n"
        );
        let sums = parse_sums(&text);
        assert_eq!(sums.get("sixm.dll"), Some(&a));
        assert_eq!(sums.get("sixm_host.dll"), Some(&b.to_ascii_lowercase()));
        assert_eq!(sums.get("base save/README.md"), Some(&a));
        assert_eq!(sums.len(), 3);
    }

    fn asset(name: &str) -> crate::release::Asset {
        crate::release::Asset {
            name: name.into(),
            url: format!("https://github.com/x/y/releases/download/t/{name}"),
            size: 1,
            digest: None,
        }
    }

    #[test]
    fn multiplayer_asset_patterns_pick_the_release_files() {
        // The names of the releases read on 2026-12-18.
        let fastermp: Vec<_> = [
            "SHA256SUMS.txt",
            "sixm-mod-p11.zip",
            "sixm-server-linux-x64.tar.gz",
            "sixm-server-linux-x86_64",
            "sixm-server.exe",
            "SixM-Windows-Launcher.zip",
            "sixm.dll",
            "sixm_host.dll",
            "update.json",
        ]
        .map(asset)
        .into();
        let e = entry("traidy2222.fastermp").unwrap();
        let chosen = pick(&e.client.assets, &fastermp).unwrap();
        assert_eq!(
            chosen.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
            ["SixM-Windows-Launcher.zip"]
        );
        let s = e.server.as_ref().unwrap();
        for (os, want) in [
            ("windows", "sixm-server.exe"),
            ("linux", "sixm-server-linux-x86_64"),
        ] {
            let chosen = pick(&[s.assets[os].clone()], &fastermp).unwrap();
            assert_eq!(chosen[0].name, want);
        }
        let g2a: Vec<_> = ["GotTwoApples-1.1.0.zip"].map(asset).into();
        let e = entry("tideopl.gottwoapples").unwrap();
        assert_eq!(
            pick(&e.client.assets, &g2a).unwrap()[0].name,
            "GotTwoApples-1.1.0.zip"
        );
        let vimp: Vec<_> = [
            "SHA256SUMS.txt",
            "VI-MP-runtimes-v0.3.5-beta.8-x64.zip",
            "VI-MP-server-v0.3.5-beta.8-linux-arm64.tar.gz",
            "VI-MP-server-v0.3.5-beta.8-linux-x64.tar.gz",
            "VI-MP-server-v0.3.5-beta.8-win64.zip",
            "VI-MP-Setup-v0.3.5-beta.8-windows-x64.exe",
            "VI-MP-v0.3.5-beta.8-windows-x64.zip",
        ]
        .map(asset)
        .into();
        let e = entry("vi-mp.vi-mp").unwrap();
        assert_eq!(
            pick(&e.client.assets, &vimp).unwrap()[0].name,
            "VI-MP-v0.3.5-beta.8-windows-x64.zip"
        );
        // The stable release (v0.3.4) has no server zip: its client zip has the server.
        let s = e.server.as_ref().unwrap();
        assert!(s.comes_with_client() && s.assets.is_empty());
        let revived: Vec<_> = ["ReVIved-0.1.173-L4.1.22-Multiplayer-Windows.zip"]
            .map(asset)
            .into();
        let e = entry("revivedmp.revived-mp").unwrap();
        assert!(pick(&e.client.assets, &revived).is_ok());
        let s = e.server.as_ref().unwrap();
        assert!(pick(&[s.assets["windows"].clone()], &revived).is_err());
        let older: Vec<_> = ["ReVIved-0.1.169-server-windows-x86_64.zip"]
            .map(asset)
            .into();
        assert!(pick(&[s.assets["windows"].clone()], &older).is_ok());
        assert!(pick(&["^nothing$".into()], &revived).is_err());
        assert!(pick(&["(".into()], &revived).is_err());
    }

    /// A Keystone client as the catalog would give one (none does while they are held).
    fn keystone_entry(id: &str, entry: &str, files: &[&str]) -> Entry {
        serde_json::from_value(json!({
            "id": id, "name": "Test client", "team": "tester", "repo": "tester/client",
            "license": "MIT", "kind": "multiplayer", "runtimes": ["vodka"],
            "client": { "how": "keystone", "assets": ["^x\\.zip$"], "entry": entry, "files": files }
        }))
        .unwrap()
    }

    #[test]
    fn multiplayer_mod_json_conflicts_with_every_other_client() {
        let e = keystone_entry("tester.client", "client.dll", &[]);
        let m = mod_json(&e, "p11.200");
        assert_eq!(m["id"], "tester.client");
        assert_eq!(m["version"], "11.200.0");
        assert_eq!(m["kind"], "plugin");
        assert_eq!(m["framework"]["id"], "native");
        assert_eq!(m["entry"], "client.dll");
        assert_eq!(m["builds"], json!(["*"]));
        assert_eq!(m["source"], "https://github.com/tester/client");
        assert_eq!(
            m["conflicts"],
            json!(other_keystone_clients("tester.client"))
        );
        assert_eq!(semver_of("v1.1.0"), "1.1.0");
        assert_eq!(semver_of("v0.3.5-beta.8"), "0.3.5-beta.8");
        assert_eq!(semver_of("v0.1.173-l4.1.22"), "0.1.173-l4.1.22");
        assert_eq!(semver_of("launcher-v0.3.25"), "0.3.25");
        assert_eq!(semver_of("1.3"), "1.3.0");
        assert_eq!(semver_of("nightly"), "0.0.0");
    }

    #[test]
    fn multiplayer_keystone_client_lands_off_with_its_mod_json() {
        use std::io::Write;
        let t = scratch("place");
        let game = t.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let zip_path = t.join("client-1.1.0.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        for name in [
            "client-1.1.0/Client.dll",
            "client-1.1.0/Client/data.json",
            "client-1.1.0/README.md",
        ] {
            w.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(name.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        let e = keystone_entry("tester.client", "Client.dll", &["Client.dll", "Client/"]);
        let staging = t.join("staging");
        stage(&[zip_path], &staging, &e.client.files).unwrap();
        assert!(staging.join("Client.dll").is_file());
        assert!(staging.join("Client").join("data.json").is_file());
        assert!(!staging.join("README.md").exists());
        place_keystone(&e, &staging, &game, "v1.1.0").unwrap();
        let (dir, on) = mod_place(&game, &e.id).unwrap();
        assert!(!on && dir.ends_with(Path::new("mods/.disabled/tester.client")));
        let m: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("mod.json")).unwrap()).unwrap();
        assert_eq!(m["version"], "1.1.0");
        // A folder of that name the launcher did not make is left alone.
        let other = game.join("mods").join("tester.other");
        std::fs::create_dir_all(&other).unwrap();
        let o = keystone_entry("tester.other", "Client.dll", &[]);
        assert!(place_keystone(&o, &staging, &game, "v1.0.0").is_err());
        assert!(other.exists() && !other.join("mod.json").exists());
    }

    #[test]
    fn multiplayer_install_fails_soft_and_keystone_is_held() {
        let t = scratch("held");
        // Held: Install refuses a Keystone client.
        const { assert!(!KEYSTONE_CLIENTS) };
        // No catalog project uses Keystone now; a listed one says where to get it.
        assert!(catalog()
            .projects
            .iter()
            .all(|e| e.client.how != How::Keystone));
        let listed =
            install("leonidamp.leonidamp", t.clone(), t.clone(), Arc::new(|| {})).unwrap_err();
        assert!(listed.contains("LeonidaMP"));
        // Remove takes the project's folder and never the mods folder while held.
        let e = entry("vi-mp.vi-mp").unwrap();
        write_record(&client_dir(&t, &e.id), "v1").unwrap();
        std::fs::write(client_dir(&t, &e.id).join("vimp.exe"), b"x").unwrap();
        assert_eq!(installed_tag(e, &t, &t).as_deref(), Some("v1"));
        remove(e, &t, &t).unwrap();
        assert!(!home(&t, &e.id).exists());
    }

    #[test]
    fn multiplayer_zip_paths_cannot_leave_the_folder() {
        use std::io::Write;
        let t = scratch("unzip");
        let zip_path = t.join("bad.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        w.start_file("../escape.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"x").unwrap();
        w.finish().unwrap();
        let to = t.join("out");
        std::fs::create_dir_all(&to).unwrap();
        assert!(unzip(&zip_path, &to).is_err());
        assert!(!t.join("escape.txt").exists());
        assert!(
            file_name("../x").is_err()
                && file_name("a\\b").is_err()
                && file_name("sixm.dll").is_ok()
        );
        assert!(wanted("GotTwoApplesMP/x.json", &["GotTwoApplesMP/".into()]));
        assert!(!wanted("GotTwoApplesMP", &["GotTwoApplesMP/".into()]));
        assert!(wanted("anything", &[]));
    }

    #[test]
    fn multiplayer_paths_are_shown_without_the_home_folder() {
        let home = PathBuf::from(if cfg!(windows) {
            r"C:\Users\alice"
        } else {
            "/home/alice"
        });
        let local = home.join("AppData").join("Local");
        let bases = vec![
            (local.clone(), "%LOCALAPPDATA%".to_owned()),
            (home.clone(), "%USERPROFILE%".to_owned()),
            (local.join("VILauncher"), "<workspace>".to_owned()),
        ];
        let private = vec!["alice".to_owned()];
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            shorten(
                &local.join("larp").join("logs").join("sixm-host.log"),
                &bases,
                &private
            ),
            format!("%LOCALAPPDATA%{sep}larp{sep}logs{sep}sixm-host.log")
        );
        assert_eq!(
            shorten(
                &local
                    .join("VILauncher")
                    .join("logs")
                    .join("mp-a.b-server.log"),
                &bases,
                &private
            ),
            format!("<workspace>{sep}logs{sep}mp-a.b-server.log")
        );
        assert_eq!(shorten(&home, &bases, &private), "%USERPROFILE%");
        let elsewhere = PathBuf::from(if cfg!(windows) {
            r"D:\alice\game"
        } else {
            "/mnt/alice/game"
        });
        assert!(!shorten(&elsewhere, &bases, &private).contains("alice"));
        assert_eq!(
            expand(
                "{mod}/GotTwoApplesMP/profile.log",
                Path::new("L"),
                Path::new("R"),
                Some(Path::new("M")),
                None
            ),
            Some(Path::new("M").join("GotTwoApplesMP").join("profile.log"))
        );
        assert_eq!(
            expand(
                "{build}/runtime/logs",
                Path::new("L"),
                Path::new("R"),
                None,
                None
            ),
            None
        );
        assert_eq!(
            expand("{local}/../x", Path::new("L"), Path::new("R"), None, None),
            None
        );
        assert_eq!(
            expand("C:/x", Path::new("L"), Path::new("R"), None, None),
            None
        );
    }

    fn p_auto(v: &Value, id: &str) -> String {
        v["projects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap()["auto"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn multiplayer_view_serializes_as_the_window_reads_it() {
        let t = scratch("view");
        let builds = vec![Build {
            key: "skuza-oss/vodka".into(),
            repo: "skuza-oss/vodka".into(),
            name: "VODKA".into(),
            runtime: "vodka".into(),
            folder: t.join("vodka"),
            exe: PathBuf::new(),
        }];
        let mut on = BTreeMap::new();
        on.insert(
            "traidy2222.fastermp".to_owned(),
            BTreeSet::from(["skuza-oss/vodka".to_owned()]),
        );
        let i = Inputs {
            ws: &t,
            game: Path::new(""),
            keystone: false,
            builds: &builds,
            on: &on,
        };
        let ctx = online::Context {
            ws: t.clone(),
            game: PathBuf::new(),
            builds: builds.clone(),
            chosen: None,
            ask: ServersAsk::default(),
            ..Default::default()
        };
        let v = serde_json::to_value(view(&i, &ctx, Arc::new(|| {}))).unwrap();
        assert_eq!(v["setup"]["build"], "skuza-oss/vodka");
        assert_eq!(v["join"], Value::Null);
        assert_eq!(p_auto(&v, "vi-mp.vi-mp"), "full");
        assert_eq!(p_auto(&v, "traidy2222.fastermp"), "until-game");
        assert_eq!(p_auto(&v, "tideopl.gottwoapples"), "guided");
        assert_eq!(v["game_folder"], false);
        let p = v["projects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "traidy2222.fastermp")
            .unwrap();
        assert_eq!(p["how"], "launcher");
        assert_eq!(p["kind"], "multiplayer");
        assert_eq!(p["job"], json!({"state": "idle"}));
        // `on` is for Keystone clients only.
        assert_eq!(
            p["builds"][0],
            json!({"repo": "skuza-oss/vodka", "name": "VODKA", "runtime": "vodka", "on": false})
        );
        assert_eq!(v["clashes"], json!([]));
        assert_eq!(p["installed"], Value::Null);
        assert_eq!(p["latest"], Value::Null);
        let coop = v["projects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "vyksav.4playerscoop")
            .unwrap();
        assert_eq!(coop["kind"], "local-coop");
        assert_eq!(coop["builds"][0]["on"], false);
        assert!(coop["logs"][0]["path"]
            .as_str()
            .unwrap()
            .starts_with("<workspace>"));
        let job = Job::Working {
            what: What::Install,
            done: None,
        };
        assert_eq!(
            serde_json::to_value(job).unwrap(),
            json!({"state": "working", "what": "install", "done": null})
        );
        assert_eq!(
            serde_json::to_value(Job::Failed { error: "x".into() }).unwrap(),
            json!({"state": "failed", "error": "x"})
        );
    }
}

// --- Clashes --------------------------------------------------------------------------------

/// `name` against a catalog file name, any case; `*` matches any run of characters.
pub(crate) fn glob_match(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.to_ascii_lowercase(), name.to_ascii_lowercase());
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == n;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !n.starts_with(first) || n.len() < first.len() + last.len() || !n.ends_with(last) {
        return false;
    }
    let mut rest = &n[first.len()..n.len() - last.len()];
    for part in &parts[1..parts.len() - 1] {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    true
}

/// The mods folders a build's runner reads: beside its program, larp's `Larp\mods`, the one
/// beside `bin\`, and for VIctory and ReVIctory the shared one in `%LOCALAPPDATA%`.
fn mods_folders(b: &Build, local: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![b.folder.join("mods"), b.folder.join("Larp").join("mods")];
    if b.folder
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("bin"))
    {
        if let Some(parent) = b.folder.parent() {
            dirs.push(parent.join("mods"));
        }
    }
    match b.runtime.as_str() {
        "victory" => dirs.push(local.join("victory").join("mods")),
        "revictory" => dirs.push(local.join("revictory").join("mods")),
        _ => {}
    }
    dirs.dedup();
    dirs.retain(|d| d.is_dir());
    dirs
}

/// The builds where two or more projects' client files sit in the mods folders the build
/// reads. Read only: nothing is moved or deleted.
pub(crate) fn clashes(builds: &[Build]) -> Vec<Clash> {
    clashes_in(builds, &crate::brand::local_base())
}

/// The multiplayer clients whose files are in a build's mods folders.
pub(crate) fn clients_in(b: &Build, local: &Path) -> Vec<&'static Entry> {
    let names: Vec<String> = mods_folders(b, local)
        .iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .collect();
    catalog()
        .projects
        .iter()
        .filter(|e| {
            e.client_files
                .iter()
                .any(|p| names.iter().any(|n| glob_match(p, n)))
        })
        .collect()
}

fn clashes_in(builds: &[Build], local: &Path) -> Vec<Clash> {
    let mut out = Vec::new();
    for b in builds {
        let projects: Vec<String> = clients_in(b, local)
            .into_iter()
            .map(|e| e.name.clone())
            .collect();
        if projects.len() >= 2 {
            out.push(Clash {
                repo: b.repo.clone(),
                name: b.name.clone(),
                projects,
            });
        }
    }
    out
}

// --- Server browser -------------------------------------------------------------------------

/// A list is read again after this, unless the player asks sooner.
const LIST_KEPT: Duration = Duration::from_secs(60);
const LIST_TIMEOUT: Duration = Duration::from_secs(8);
const LIST_BYTES: u64 = 2 * 1024 * 1024;
const LIST_SERVERS: usize = 1000;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ServerEntry {
    pub project: String,
    pub name: String,
    pub description: Option<String>,
    pub address: String,
    pub players: u32,
    pub max_players: Option<u32>,
    pub version: Option<String>,
    pub tags: Vec<String>,
    pub official: bool,
    pub locked: bool,
    pub website: Option<String>,
    pub join_link: Option<String>,
    pub playable: bool,
    pub mine: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ListState {
    pub project: String,
    pub name: String,
    pub ok: bool,
    pub count: usize,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Servers {
    pub servers: Vec<ServerEntry>,
    pub lists: Vec<ListState>,
    pub read_at: u64,
}

/// What the browser needs from the launcher, taken while it is held, so the lists are read
/// without holding it.
#[derive(Clone, Debug, Default)]
pub(crate) struct ServersAsk {
    /// Projects that run on one of the player's installed builds.
    pub playable: BTreeSet<String>,
    /// The servers the launcher hosts: project id and its ports.
    pub hosting: Vec<(String, Vec<u16>)>,
}

impl ServersAsk {
    pub(crate) fn new(builds: &[Build]) -> ServersAsk {
        let playable = catalog()
            .projects
            .iter()
            .filter(|e| builds.iter().any(|b| runs_on(e, &b.runtime)))
            .map(|e| e.id.clone())
            .collect();
        let hosting = running_servers()
            .into_iter()
            .filter_map(|(id, _)| {
                let ports = entry(&id)
                    .ok()?
                    .server
                    .as_ref()?
                    .ports
                    .iter()
                    .map(|p| p.port)
                    .collect();
                Some((id, ports))
            })
            .collect();
        ServersAsk { playable, hosting }
    }
}

/// A host as a list gives it: IPv4, `[IPv6]`, or a name of `A-Z a-z 0-9 . -` (1 to 253).
fn valid_host(host: &str) -> bool {
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return inner.parse::<std::net::Ipv6Addr>().is_ok();
    }
    if host.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    (1..=253).contains(&host.len())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-'])
}

/// `host:port` checked: None when the host or the port (1 to 65535) is not valid.
pub(crate) fn address(host: &str, port: u64) -> Option<String> {
    let host = host.trim();
    // A bare IPv6 address gets its brackets.
    let host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    (valid_host(&host) && (1..=65535).contains(&port)).then(|| format!("{host}:{port}"))
}

/// `host:port` (or `[v6]:port`) split and checked.
pub(crate) fn split_address(text: &str) -> Option<(String, u16)> {
    let text = text.trim();
    let (host, port) = if text.starts_with('[') {
        let end = text.find("]:")?;
        (&text[..=end], &text[end + 2..])
    } else {
        let (host, port) = text.rsplit_once(':')?;
        if host.contains(':') {
            return None;
        }
        (host, port)
    };
    let port: u64 = port.parse().ok()?;
    let checked = address(host, port)?;
    let (host, port) = checked.rsplit_once(':')?;
    Some((host.to_owned(), port.parse().ok()?))
}

/// A join link built from a checked address, never from text a list gives.
pub(crate) fn join_link(kind: JoinKind, address: &str) -> Option<String> {
    let (host, port) = split_address(address)?;
    let scheme = match kind {
        JoinKind::Vimp => "vimp",
        JoinKind::Americasm => "americasm",
    };
    Some(format!("{scheme}://connect/{host}:{port}"))
}

/// Text from a list as plain text: control characters out, trimmed to `max` characters.
fn plain(text: &str, max: usize) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    cleaned
        .trim()
        .chars()
        .take(max)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn text(v: &Value, max: usize) -> Option<String> {
    let t = match v {
        Value::String(s) => plain(s, max),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!t.is_empty()).then_some(t)
}

fn count(v: &Value) -> Option<u32> {
    match v {
        Value::Number(n) => n.as_u64().map(|n| n.min(u32::MAX as u64) as u32),
        // FasterMP lists its players by name: only how many is kept.
        Value::Array(names) => Some(names.len() as u32),
        _ => None,
    }
}

fn website(v: &Value) -> Option<String> {
    let url = v.as_str()?.trim();
    (url.starts_with("https://")
        && url.len() > 8
        && url.len() <= 300
        && !url.chars().any(|c| c.is_whitespace() || c.is_control()))
    .then(|| url.to_owned())
}

/// One list's answer as entries for `project`: each checked, the ones that fail left out.
pub(crate) fn parse_list(format: Format, project: &Entry, body: &Value) -> Vec<ServerEntry> {
    let rows = match format {
        Format::Americasm => body.as_array(),
        _ => body["servers"].as_array(),
    };
    let mut out = Vec::new();
    for s in rows.into_iter().flatten().take(LIST_SERVERS) {
        let addr = match format {
            Format::Vimp => s["ip"]
                .as_str()
                .and_then(|ip| address(ip, s["port"].as_u64()?)),
            Format::Fastermp => s["join"]
                .as_str()
                .and_then(split_address)
                .map(|(h, p)| format!("{h}:{p}"))
                .or_else(|| address(s["address"].as_str()?, s["port"].as_u64()?)),
            Format::Gottwoapples | Format::Leonidamp => s["address"]
                .as_str()
                .and_then(split_address)
                .map(|(h, p)| format!("{h}:{p}")),
            // Its join_url is not trusted: only the endpoint, checked, makes the address.
            Format::Americasm => s["endpoint"]
                .as_str()
                .and_then(split_address)
                .map(|(h, p)| format!("{h}:{p}")),
        };
        let Some(addr) = addr else {
            continue;
        };
        if format == Format::Leonidamp && s["online"] == false {
            continue;
        }
        let Some(name) = text(&s["name"], 80) else {
            continue;
        };
        let version = match format {
            Format::Gottwoapples => text(&s["mp_version"], 40),
            _ => text(&s["version"], 40),
        };
        let max = match format {
            Format::Leonidamp => &s["maxPlayers"],
            _ => &s["max_players"],
        };
        let locked = match format {
            Format::Vimp => s["locked"] == true,
            Format::Americasm => s["whitelisted"] == true,
            _ => false,
        };
        let tags = s["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| text(t, 40))
            .take(10)
            .collect();
        out.push(ServerEntry {
            project: project.id.clone(),
            name,
            description: text(&s["description"], 200),
            join_link: project.join.and_then(|kind| join_link(kind, &addr)),
            address: addr,
            players: count(&s["players"]).unwrap_or(0),
            max_players: count(max),
            version,
            tags,
            official: s["official"] == true,
            locked,
            website: website(&s["website"]),
            playable: false,
            mine: false,
        });
    }
    out
}

fn read_list(url: &str) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(LIST_TIMEOUT)
        .user_agent(crate::brand::USER_AGENT)
        .redirects(3)
        .build();
    let response = agent.get(url).call().map_err(|error| match error {
        ureq::Error::Status(code, _) => format!("the list answered {code}"),
        _ => "the list did not answer".to_owned(),
    })?;
    let mut body = Vec::new();
    response
        .into_reader()
        .take(LIST_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|_| "the list stopped answering".to_owned())?;
    if body.len() as u64 > LIST_BYTES {
        return Err("the list is too large".into());
    }
    serde_json::from_slice(&body).map_err(|_| "the list's answer could not be read".into())
}

type ListRead = (String, Result<Vec<ServerEntry>, String>);

fn list_cache() -> &'static Mutex<Option<(Instant, u64, Vec<ListRead>)>> {
    static CACHE: Mutex<Option<(Instant, u64, Vec<ListRead>)>> = Mutex::new(None);
    &CACHE
}

/// Every project's public server list, read at once (one thread each) and kept for a minute
/// (`again` reads them now).
pub(crate) fn servers(ask: &ServersAsk, again: bool) -> Servers {
    let cached = list_cache()
        .lock()
        .unwrap()
        .clone()
        .filter(|(at, _, _)| !again && at.elapsed() < LIST_KEPT);
    let (read_at, reads) = match cached {
        Some((_, read_at, reads)) => (read_at, reads),
        None => {
            let reads = read_all();
            let read_at = std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or_default();
            *list_cache().lock().unwrap() = Some((Instant::now(), read_at, reads.clone()));
            (read_at, reads)
        }
    };
    assemble(ask, read_at, reads)
}

fn read_all() -> Vec<ListRead> {
    if cfg!(test) {
        return Vec::new();
    }
    read_all_now()
}

/// Every list, read now (one thread each). Tests use it directly for the live check only.
fn read_all_now() -> Vec<ListRead> {
    let threads: Vec<_> = catalog()
        .projects
        .iter()
        .filter_map(|e| {
            let list = e.list.clone()?;
            let id = e.id.clone();
            Some(std::thread::spawn(move || {
                let e = entry(&id).ok();
                let result = read_list(&list.url).map(|body| {
                    e.map(|e| parse_list(list.format, e, &body))
                        .unwrap_or_default()
                });
                (id, result)
            }))
        })
        .collect();
    threads.into_iter().filter_map(|t| t.join().ok()).collect()
}

fn assemble(ask: &ServersAsk, read_at: u64, reads: Vec<ListRead>) -> Servers {
    let mut servers = Vec::new();
    let mut lists = Vec::new();
    for (id, result) in reads {
        let name = entry(&id)
            .map(|e| e.name.clone())
            .unwrap_or_else(|_| id.clone());
        match result {
            Ok(entries) => {
                lists.push(ListState {
                    project: id.clone(),
                    name,
                    ok: true,
                    count: entries.len(),
                    error: None,
                });
                for mut s in entries {
                    s.playable = ask.playable.contains(&s.project);
                    let port = split_address(&s.address).map(|(_, p)| p);
                    s.mine = ask.hosting.iter().any(|(hid, ports)| {
                        *hid == s.project && port.is_some_and(|p| ports.contains(&p))
                    });
                    servers.push(s);
                }
            }
            Err(error) => lists.push(ListState {
                project: id,
                name,
                ok: false,
                count: 0,
                error: Some(error),
            }),
        }
    }
    servers.sort_by(|a, b| b.players.cmp(&a.players).then_with(|| a.name.cmp(&b.name)));
    Servers {
        servers,
        lists,
        read_at,
    }
}

#[cfg(test)]
mod browser_tests {
    use super::*;

    /// Reads every project's real public list (network): `cargo test live_lists -- --ignored
    /// --nocapture`. Never run by CI; prints only counts, so no server or player data is kept.
    #[test]
    #[ignore]
    fn live_lists() {
        let found = assemble(&ServersAsk::default(), 0, read_all_now());
        for list in &found.lists {
            let joinable = found
                .servers
                .iter()
                .filter(|s| s.project == list.project && s.join_link.is_some())
                .count();
            println!(
                "{:<14} ok={} servers={} with_link={} error={:?}",
                list.name, list.ok, list.count, joinable, list.error
            );
        }
        assert!(
            found.lists.iter().filter(|l| l.ok).count() >= 3,
            "most lists should answer"
        );
    }

    fn fixture(name: &str) -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("multiplayer")
            .join("fixtures")
            .join(format!("{name}.json"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn multiplayer_lists_parse_into_checked_entries() {
        let vimp = entry("vi-mp.vi-mp").unwrap();
        let v = parse_list(Format::Vimp, vimp, &fixture("vimp"));
        assert_eq!(v.len(), 2, "{v:?}");
        assert_eq!(v[0].address, "203.0.113.10:7788");
        assert_eq!(
            v[0].join_link.as_deref(),
            Some("vimp://connect/203.0.113.10:7788")
        );
        assert!(v[0].official && !v[0].locked && v[0].max_players == Some(32));

        let fastermp = entry("traidy2222.fastermp").unwrap();
        let f = parse_list(Format::Fastermp, fastermp, &fixture("fastermp"));
        assert_eq!(f.len(), 2, "{f:?}");
        assert_eq!(f[0].players, 3);
        assert_eq!(f[0].address, "play.example.com:14684");
        assert_eq!(f[1].address, "203.0.113.20:30120");
        assert!(f.iter().all(|s| s.join_link.is_none()));
        // Player names never come through: only their count.
        let text = serde_json::to_string(&f).unwrap();
        assert!(!text.contains("PlayerOne") && !text.contains("PlayerTwo"));
        assert!(f[0]
            .description
            .as_deref()
            .is_some_and(|d| !d.contains('\u{7}')));

        let g = parse_list(
            Format::Gottwoapples,
            entry("tideopl.gottwoapples").unwrap(),
            &fixture("gottwoapples"),
        );
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].version.as_deref(), Some("1.1.0"));

        let am = entry("vonsek.americasm").unwrap();
        let a = parse_list(Format::Americasm, am, &fixture("americasm"));
        // The one without an endpoint is left out; its join_url is never used.
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(
            a[0].join_link.as_deref(),
            Some("americasm://connect/203.0.113.30:30120")
        );
        assert_eq!(a[0].website.as_deref(), Some("https://example.com"));
        assert!(a[0].locked);

        let l = parse_list(
            Format::Leonidamp,
            entry("leonidamp.leonidamp").unwrap(),
            &fixture("leonidamp"),
        );
        assert_eq!(l.len(), 1, "offline servers are left out: {l:?}");
        assert_eq!(l[0].max_players, Some(64));
    }

    #[test]
    fn multiplayer_addresses_and_links_are_checked() {
        assert_eq!(
            split_address("203.0.113.5:7788"),
            Some(("203.0.113.5".into(), 7788))
        );
        assert_eq!(
            split_address("[2001:db8::1]:30120"),
            Some(("[2001:db8::1]".into(), 30120))
        );
        assert_eq!(
            address("2001:db8::1", 1).as_deref(),
            Some("[2001:db8::1]:1")
        );
        assert_eq!(split_address("host.example.com:0"), None);
        assert_eq!(split_address("host.example.com:65536"), None);
        assert_eq!(split_address("bad host:1"), None);
        assert_eq!(split_address("evil/../x:1"), None);
        assert_eq!(split_address("a.b&calc:1"), None);
        assert_eq!(split_address("https://x.trycloudflare.com"), None);
        assert_eq!(
            join_link(JoinKind::Americasm, "h.example.com:5").as_deref(),
            Some("americasm://connect/h.example.com:5")
        );
        assert_eq!(join_link(JoinKind::Vimp, "x\"y:5"), None);
        assert_eq!(plain("  a\u{0}b\nc  ", 80), "a b c");
        assert_eq!(plain(&"x".repeat(300), 80).len(), 80);
        assert_eq!(website(&json!("http://example.com")), None);
        assert_eq!(website(&json!("javascript:alert(1)")), None);
    }

    #[test]
    fn multiplayer_servers_mark_playable_and_mine() {
        let fastermp = entry("traidy2222.fastermp").unwrap();
        let f = parse_list(Format::Fastermp, fastermp, &fixture("fastermp"));
        let ask = ServersAsk {
            playable: BTreeSet::from(["traidy2222.fastermp".to_owned()]),
            hosting: vec![("traidy2222.fastermp".into(), vec![30120])],
        };
        let reads = vec![
            ("traidy2222.fastermp".to_owned(), Ok(f)),
            (
                "vi-mp.vi-mp".to_owned(),
                Err("the list did not answer".to_owned()),
            ),
        ];
        let s = assemble(&ask, 1, reads);
        assert_eq!(s.servers.len(), 2);
        assert!(s.servers[0].players >= s.servers[1].players);
        assert!(s.servers.iter().all(|x| x.playable));
        assert_eq!(s.servers.iter().filter(|x| x.mine).count(), 1);
        assert!(s.lists.iter().any(|l| !l.ok && l.error.is_some()));
    }

    #[test]
    fn multiplayer_clashes_name_builds_with_two_clients() {
        assert!(glob_match("revived*.dll", "ReVIved-Client.dll"));
        assert!(glob_match("sixm.dll", "SIXM.DLL"));
        assert!(!glob_match("revived*.dll", "revived.asi"));
        let t = std::env::temp_dir().join(format!("vilauncher-mp-clash-{}", std::process::id()));
        let build = t.join("vodka");
        let mods = build.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("sixm.dll"), b"x").unwrap();
        let b = Build {
            key: "a/vodka".into(),
            repo: "a/vodka".into(),
            name: "VODKA".into(),
            runtime: "vodka".into(),
            folder: build.clone(),
            exe: PathBuf::new(),
        };
        assert!(clashes_in(std::slice::from_ref(&b), &t.join("local")).is_empty());
        std::fs::write(mods.join("vimp.asi"), b"x").unwrap();
        let c = clashes_in(std::slice::from_ref(&b), &t.join("local"));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].projects, ["FasterMP", "VI-MP"]);
        assert!(mods.join("sixm.dll").is_file() && mods.join("vimp.asi").is_file());
        let _ = std::fs::remove_dir_all(&t);
    }
}
