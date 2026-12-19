//! Privacy for multiplayer (docs/MULTIPLAYER.md, "Privacy and streamer mode").
//!
//! - The name other players see: the player's own ([`check_name`]: 2 to 24 letters, digits,
//!   spaces and `- _ .`, never this PC's name or the user name), else a new random one for each
//!   join ([`random_name`]). The PC's names never reach a client from the launcher.
//! - Each catalog project's `privacy` block: what its client does with the player's data
//!   (read from its source) and, where the client has one, the switch that turns it off.
//!   [`plan`] makes the flags, variables, commands of its own CLI and config-file edits a join
//!   applies before the client starts; [`apply_file`] edits a client's own config file (a backup
//!   `.vilauncher-bak` once), never its programs.
//! - Streamer mode: [`mask`] hides addresses and folders in copied details and CLI output.

use super::*;
use std::ffi::OsString;

/// What a client does with the player's data (types.ts `MpPrivacyItem.what`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum What {
    Name,
    DiscordPresence,
    SteamPresence,
    BugUpload,
    CrashUpload,
    Telemetry,
    Account,
    SelfUpdate,
    Relay,
    Voice,
    Address,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OnOff {
    On,
    Off,
}

/// How a client's config file is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum FileFormat {
    /// The whole file is the value (FasterMP's `discord.txt`, `name.txt`).
    Text,
    /// `key=value` lines (AmericasM's `bug-reports.txt`).
    Kv,
    /// `[section]` and `key = value` (GotTwoApples' `mp.ini`).
    Ini,
    /// A top-level `key = value` of a TOML file, the value as TOML (ReVIved's `launcher.toml`).
    Toml,
}

/// The switch the client itself offers. `{name}` in a value is the player's name.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum Switch {
    /// Arguments added to the command the join starts the game with.
    Flag { args: Vec<String> },
    /// A variable set on the client's process.
    Env { name: String, value: String },
    /// A command of the client's own CLI, run before the start (`vimp config discord off`).
    ConfigCmd { args: Vec<String> },
    /// A key in the client's own config file (`{local}`, `{roaming}` or `{build}` first).
    ConfigFile {
        path: String,
        format: FileFormat,
        #[serde(default)]
        section: Option<String>,
        #[serde(default)]
        key: Option<String>,
        value: String,
        /// Make the folder when it is missing (the client's fixed data folder). Off: a missing
        /// folder means the client keeps its settings elsewhere, and nothing is written.
        #[serde(default)]
        create: bool,
    },
}

/// One entry of a project's `privacy` block.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Spec {
    pub what: What,
    /// What the client does when nobody changes it.
    pub default: OnOff,
    #[serde(default)]
    pub switch: Option<Switch>,
    /// The client asks for it in its own window (its own name field, its own sign-in).
    #[serde(default)]
    pub own: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ItemState {
    Off,
    Set,
    On,
    Own,
}

/// types.ts `MpPrivacyItem`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Item {
    pub what: What,
    pub state: ItemState,
    pub line: String,
    /// The launcher turns it off and the player may allow it (never the name).
    pub can_allow: bool,
    /// The player allowed it for this project: the launcher leaves it to the client.
    pub allowed: bool,
}

/// The items the player allowed, by project id (`Saved::mp_privacy_allowed`).
pub(crate) type Allowed = BTreeMap<String, BTreeSet<What>>;

/// Whether the player may allow `what` for `e`: the launcher has a switch for it, and it is
/// not the name (the name rule can't be loosened).
pub(crate) fn can_allow(e: &Entry, what: What) -> bool {
    what != What::Name
        && e.privacy
            .iter()
            .any(|s| s.what == what && s.switch.is_some())
}

/// types.ts `MpPrivacy`.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Privacy {
    pub name: Option<String>,
    pub suggested: String,
    pub streamer: bool,
    pub public_ack: bool,
}

pub(crate) fn view(ctx: &online::Context) -> Privacy {
    Privacy {
        name: ctx.name.clone(),
        suggested: suggested().to_owned(),
        streamer: ctx.streamer,
        public_ack: ctx.public_ack,
    }
}

fn label(what: What) -> &'static str {
    match what {
        What::Name => msg_str!("Your name"),
        What::DiscordPresence => msg_str!("Discord status"),
        What::SteamPresence => msg_str!("Steam status"),
        What::BugUpload => msg_str!("Bug reports"),
        What::CrashUpload => msg_str!("Crash reports"),
        What::Telemetry => msg_str!("Usage statistics"),
        What::Account => msg_str!("Account"),
        What::SelfUpdate => msg_str!("Self-update"),
        What::Relay => msg_str!("Relay"),
        What::Voice => msg_str!("Voice chat"),
        What::Address => msg_str!("Your network address"),
    }
}

/// The project's privacy items for its page: one per `what`, the launcher's switch first.
/// `allowed`: what the player allowed for this project.
pub(crate) fn items(e: &Entry, allowed: &BTreeSet<What>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    for s in &e.privacy {
        let can = s.switch.is_some() && s.what != What::Name;
        let is_allowed = can && allowed.contains(&s.what);
        let state = if is_allowed {
            ItemState::On
        } else if s.switch.is_some() {
            if s.what == What::Name {
                ItemState::Set
            } else {
                ItemState::Off
            }
        } else if s.own {
            ItemState::Own
        } else if s.default == OnOff::Off {
            ItemState::Off
        } else {
            ItemState::On
        };
        let what = label(s.what);
        let line = match (state, s.what, s.switch.is_some()) {
            _ if is_allowed => allowed_line(s.what),
            (ItemState::Set, _, _) => {
                msg_str!("Your name: the one you pick in the launcher, else a random one").into()
            }
            (ItemState::Off, _, true) => msg!("{what}: off (set by the launcher)"),
            (ItemState::Off, _, false) => msg!("{what}: off unless you turn it on"),
            (ItemState::Own, _, _) => msg!("{what}: set in the client's own window"),
            (ItemState::On, What::Name, _) => {
                msg_str!("Your name: the client picks it, the launcher can't set it").into()
            }
            (ItemState::On, _, _) => msg!("{what}: on (the launcher can't turn it off)"),
        };
        match out.iter_mut().find(|i| i.what == s.what) {
            // The launcher's own switch wins over what the client does by itself.
            Some(i) if matches!(i.state, ItemState::Off | ItemState::Set) => {}
            Some(i) => {
                if s.switch.is_some() {
                    *i = Item {
                        what: s.what,
                        state,
                        line,
                        can_allow: can,
                        allowed: is_allowed,
                    };
                }
            }
            None => out.push(Item {
                what: s.what,
                state,
                line,
                can_allow: can,
                allowed: is_allowed,
            }),
        }
    }
    out
}

// --- The name -------------------------------------------------------------------------------

/// This PC's names: its computer name and the user's name.
fn pc_names() -> (Vec<String>, Vec<String>) {
    let mut pc: Vec<String> = ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .collect();
    if let Ok(text) = std::fs::read_to_string("/etc/hostname") {
        pc.push(text.trim().to_owned());
    }
    let user = ["USERNAME", "USER", "LOGNAME"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .collect();
    (pc, user)
}

fn same(a: &str, b: &str) -> bool {
    let strip = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let (a, b) = (a.trim(), b.trim());
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a.to_lowercase() == b.to_lowercase() {
        return true;
    }
    let (sa, sb) = (strip(a), strip(b));
    !sa.is_empty() && sa == sb
}

/// The name the player typed, trimmed, or why not: 2 to 24 letters, digits, spaces, `-`, `_`
/// or `.`, and neither a `pc` name nor a `user` name (in any case, also with the rest stripped).
pub(crate) fn check_name_against(
    name: &str,
    pc: &[String],
    user: &[String],
) -> Result<String, String> {
    let name = name.trim();
    let len = name.chars().count();
    let fine = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.');
    if !(2..=24).contains(&len) || !name.chars().all(fine) {
        return Err(msg_str!(
            "A name is 2 to 24 letters, digits, spaces, dots, dashes or underscores."
        )
        .into());
    }
    if pc.iter().any(|p| same(name, p)) {
        return Err(msg_str!(
            "That is this PC's name: pick another, so other players don't see it."
        )
        .into());
    }
    if user.iter().any(|u| same(name, u)) {
        return Err(msg_str!(
            "That is your user name on this PC: pick another, so other players don't see it."
        )
        .into());
    }
    Ok(name.to_owned())
}

/// [`check_name_against`] this PC's own names.
pub(crate) fn check_name(name: &str) -> Result<String, String> {
    let (pc, user) = pc_names();
    check_name_against(name, &pc, &user)
}

fn random_digits() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    if let Ok(d) = std::time::SystemTime::now().duration_since(UNIX_EPOCH) {
        h.write_u128(d.as_nanos());
    }
    (h.finish() % 10_000) as u32
}

/// A new random name, `Player-` and four digits; never derived from the PC.
pub(crate) fn random_name() -> String {
    let (pc, user) = pc_names();
    loop {
        let name = format!("Player-{:04}", random_digits());
        if check_name_against(&name, &pc, &user).is_ok() {
            return name;
        }
    }
}

/// Whether `name` has the form of the launcher's random names (`Player-` and four digits).
pub(crate) fn is_random_name(name: &str) -> bool {
    name.strip_prefix("Player-")
        .is_some_and(|d| d.len() == 4 && d.bytes().all(|b| b.is_ascii_digit()))
}

/// The suggestion the window shows: one random name for this run of the launcher.
pub(crate) fn suggested() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(random_name)
}

/// The name a join passes: the saved one while it still passes [`check_name`], else a new
/// random one; and whether it is random.
pub(crate) fn join_name(saved: Option<&str>) -> (String, bool) {
    match saved.and_then(|n| check_name(n).ok()) {
        Some(name) => (name, false),
        None => (random_name(), true),
    }
}

// --- What a join applies --------------------------------------------------------------------

/// A config-file key to write before the start.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FileEdit {
    pub what: What,
    pub path: PathBuf,
    pub format: FileFormat,
    pub section: Option<String>,
    pub key: Option<String>,
    pub value: String,
    pub create: bool,
}

/// What a join applies before the client starts, and its lines.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    /// Added to the start command (only when it starts the game with arguments).
    pub flags: Vec<OsString>,
    pub env: Vec<(String, String)>,
    /// Arguments of the client's own CLI, each run before the start.
    pub commands: Vec<(What, Vec<OsString>)>,
    pub files: Vec<FileEdit>,
    /// Each switch the plan applies, once per `what` (not the name).
    pub off: Vec<What>,
    /// What the player allowed, so the plan left it to the client, once per `what`.
    pub allowed: Vec<What>,
}

impl Plan {
    /// The plan turns something off: a failed join offers to review it.
    pub(crate) fn applies_any(&self) -> bool {
        !self.off.is_empty()
    }
}

/// Where a catalog path's `{local}`, `{roaming}` and `{build}` are.
pub(crate) struct Roots<'a> {
    pub local: &'a Path,
    pub roaming: &'a Path,
    pub build: Option<&'a Path>,
}

/// The switches of `e` for a join as `name`. `flags_apply`: the start command takes arguments
/// (a guided start opens the client's own launcher with none). `tool`: the client has its own
/// CLI program for `config-cmd` switches. `allowed`: what the player allowed for `e` (skipped;
/// never the name).
pub(crate) fn plan(
    e: &Entry,
    name: &str,
    roots: &Roots,
    flags_apply: bool,
    tool: bool,
    allowed: &BTreeSet<What>,
) -> Plan {
    let fill = |v: &str| v.replace("{name}", name);
    let mut p = Plan::default();
    for s in &e.privacy {
        let Some(switch) = &s.switch else { continue };
        if s.what != What::Name && allowed.contains(&s.what) {
            if !p.allowed.contains(&s.what) {
                p.allowed.push(s.what);
            }
            continue;
        }
        let applied = match switch {
            Switch::Flag { args } if flags_apply => {
                p.flags.extend(args.iter().map(|a| OsString::from(fill(a))));
                true
            }
            Switch::Flag { .. } => false,
            Switch::Env { name: var, value } => {
                p.env.push((var.clone(), fill(value)));
                true
            }
            Switch::ConfigCmd { args } if tool => {
                p.commands.push((
                    s.what,
                    args.iter().map(|a| OsString::from(fill(a))).collect(),
                ));
                true
            }
            Switch::ConfigCmd { .. } => false,
            Switch::ConfigFile {
                path,
                format,
                section,
                key,
                value,
                create,
            } => match expand(path, roots.local, roots.roaming, None, roots.build) {
                // A folder the client has not made (and that is not its fixed one): it keeps
                // its settings elsewhere, so nothing is written there.
                Some(path) if !*create && !path.parent().is_some_and(Path::is_dir) => false,
                Some(path) => {
                    p.files.push(FileEdit {
                        what: s.what,
                        path,
                        format: *format,
                        section: section.clone(),
                        key: key.clone(),
                        value: fill(value),
                        create: *create,
                    });
                    true
                }
                None => false,
            },
        };
        if applied && s.what != What::Name && !p.off.contains(&s.what) {
            p.off.push(s.what);
        }
    }
    p
}

/// The join's line for a switch it applied ("Discord status off").
pub(crate) fn off_line(what: What) -> String {
    let what = label(what);
    msg!("{what} off")
}

/// The line for an item the player allowed ("Discord status: allowed by you").
pub(crate) fn allowed_line(what: What) -> String {
    let what = label(what);
    msg!("{what}: allowed by you")
}

/// The join's line when a switch could not be applied.
pub(crate) fn failed_line(what: What, error: &str) -> String {
    let what = label(what);
    msg!("{what} could not be turned off: {error}")
}

pub(crate) fn name_line(name: &str, random: bool) -> String {
    if random {
        msg!("Joining as {name} (random)")
    } else {
        msg!("Joining as {name}")
    }
}

/// `text` with `key` set to `value` in the file's format.
pub(crate) fn edited(
    text: &str,
    format: FileFormat,
    section: Option<&str>,
    key: Option<&str>,
    value: &str,
) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let key = match (format, key) {
        (FileFormat::Text, _) | (_, None) => return value.to_owned(),
        (_, Some(k)) => k,
    };
    let sep = match format {
        FileFormat::Kv => "=",
        _ => " = ",
    };
    let is_key = |line: &str| {
        line.split_once('=')
            .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    };
    let new_line = format!("{key}{sep}{value}");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = |l: &str| l.trim_start().starts_with('[');
    // The lines the key may be in: the section's, or (kv, toml) the top ones.
    let (start, end) = match (format, section) {
        (FileFormat::Ini, Some(section)) => {
            let want = format!("[{}]", section.to_ascii_lowercase());
            match lines
                .iter()
                .position(|l| l.trim().to_ascii_lowercase() == want)
            {
                Some(at) => {
                    let end = lines[at + 1..]
                        .iter()
                        .position(|l| header(l))
                        .map_or(lines.len(), |n| at + 1 + n);
                    (at + 1, end)
                }
                None => {
                    if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                        lines.push(String::new());
                    }
                    lines.push(format!("[{section}]"));
                    let at = lines.len();
                    (at, at)
                }
            }
        }
        (FileFormat::Toml, _) => (
            0,
            lines.iter().position(|l| header(l)).unwrap_or(lines.len()),
        ),
        _ => (0, lines.len()),
    };
    match (start..end).find(|&i| is_key(&lines[i])) {
        Some(i) => lines[i] = new_line,
        None => {
            // After the section's last line that is not blank.
            let mut at = end;
            while at > start && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            lines.insert(at, new_line);
        }
    }
    let mut out = lines.join(nl);
    out.push_str(nl);
    out
}

/// Writes one key of a client's own config file: a backup `<file>.vilauncher-bak` once,
/// before the launcher first changes it. Ok(false): the folder is not there (and is not made),
/// so nothing was written.
pub(crate) fn apply_file(edit: &FileEdit) -> Result<bool, String> {
    let Some(dir) = edit.path.parent() else {
        return Ok(false);
    };
    if !dir.is_dir() {
        if !edit.create {
            return Ok(false);
        }
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if std::fs::symlink_metadata(&edit.path).is_ok_and(|m| !m.is_file()) {
        return Err(msg_str!("The client's settings file is not a plain file.").into());
    }
    let old = std::fs::read_to_string(&edit.path).ok();
    let new = edited(
        old.as_deref().unwrap_or(""),
        edit.format,
        edit.section.as_deref(),
        edit.key.as_deref(),
        &edit.value,
    );
    if old.as_deref() == Some(new.as_str()) {
        return Ok(true);
    }
    if old.is_some() {
        let mut backup = edit.path.clone().into_os_string();
        backup.push(".vilauncher-bak");
        let backup = PathBuf::from(backup);
        if !backup.exists() {
            std::fs::copy(&edit.path, &backup).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(&edit.path, new).map_err(|e| e.to_string())?;
    Ok(true)
}

// --- Streamer mode --------------------------------------------------------------------------

const HIDDEN: &str = "•••";

fn mask_patterns() -> &'static [regex::Regex] {
    static RE: OnceLock<Vec<regex::Regex>> = OnceLock::new();
    RE.get_or_init(|| {
        [
            // Folders: a drive, a share, what the scrub left of a home folder, a Unix home.
            r#"[A-Za-z]:[\\/][^\r\n"'<>|]*"#,
            r#"\\\\[^\s"'<>|]+"#,
            r#"<private>[\\/]?[^\r\n"'<>|]*"#,
            r#"(?:^|[\s"'(=])/(?:home|Users|Volumes|mnt|media|run|tmp)/[^\r\n"']*"#,
            // IPv6: bracketed (with a port), eight groups, or shortened with `::`.
            r"\[[0-9A-Fa-f:.]+\](?::\d{1,5})?",
            r"\b(?:[0-9A-Fa-f]{1,4}:){7}[0-9A-Fa-f]{1,4}\b",
            r"\b(?:[0-9A-Fa-f]{1,4}:){1,6}:(?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?",
            // IPv4 (with a port), the STUN line's half-hidden one, a host with a port.
            r"\b(?:\d{1,3}\.){3}\d{1,3}(?::\d{1,5})?\b",
            r"\b\d{1,3}\.\d{1,3}\.x\.x\b",
            r"\b[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+:\d{1,5}\b",
        ]
        .iter()
        .map(|p| regex::Regex::new(p).expect("mask pattern"))
        .collect()
    })
}

/// `text` with addresses (IPv4, IPv6, host:port) and folders replaced by `•••`.
pub(crate) fn mask(text: &str) -> String {
    let mut out = text.to_owned();
    for re in mask_patterns() {
        out = re
            .replace_all(&out, |c: &regex::Captures| {
                let m = &c[0];
                // Keep the character before a Unix home that the pattern took to find it.
                match m.chars().next() {
                    Some(first)
                        if m.len() > 1
                            && !first.is_alphanumeric()
                            && m[first.len_utf8()..].starts_with('/') =>
                    {
                        format!("{first}{HIDDEN}")
                    }
                    _ => HIDDEN.to_owned(),
                }
            })
            .into_owned();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplayer_names_are_checked_and_pc_names_refused() {
        let pc = vec!["DESKTOP-AB12CD".to_string()];
        let user = vec!["alice.smith".to_string()];
        let ok = |n: &str| check_name_against(n, &pc, &user);
        assert_eq!(ok("  Lucia ").as_deref(), Ok("Lucia"));
        assert!(ok("Jason_D-2.0").is_ok());
        assert!(ok("Lúcia Caminos").is_ok());
        assert!(ok("x").is_err());
        assert!(ok(&"a".repeat(25)).is_err());
        assert!(ok("bad/name").is_err());
        assert!(ok("emoji🙂").is_err());
        // The PC's name and the user's name, in any case and with separators stripped.
        assert!(ok("desktop-ab12cd").unwrap_err().contains("PC's name"));
        assert!(ok("Desktop AB12CD").unwrap_err().contains("PC's name"));
        assert!(ok("ALICE.SMITH").unwrap_err().contains("user name"));
        assert!(ok("alice smith").unwrap_err().contains("user name"));
        assert!(ok("alice-smith").unwrap_err().contains("user name"));
        // Only the whole name: a name that merely contains it is fine.
        assert!(ok("alice smith 2").is_ok());
        // This PC's own names are refused too.
        if let Ok(user) = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }) {
            if (2..=24).contains(&user.chars().count()) {
                assert!(check_name(&user).is_err());
            }
        }
        if let Ok(pc) = std::env::var("COMPUTERNAME") {
            if (2..=24).contains(&pc.chars().count()) {
                assert!(check_name(&pc).is_err());
            }
        }
    }

    #[test]
    fn multiplayer_random_names_never_come_from_the_pc() {
        let re = regex::Regex::new(r"^Player-\d{4}$").unwrap();
        for _ in 0..50 {
            let n = random_name();
            assert!(re.is_match(&n), "{n}");
            assert!(check_name(&n).is_ok());
        }
        assert!(re.is_match(suggested()));
        assert_eq!(suggested(), suggested());
        // No saved name: a random one each time; a saved one is kept.
        let (n, random) = join_name(None);
        assert!(random && re.is_match(&n));
        assert_eq!(join_name(Some("Lucia")), ("Lucia".into(), false));
        assert!(join_name(Some("")).1);
    }

    #[test]
    fn multiplayer_privacy_blocks_parse() {
        let cat = catalog();
        for id in [
            "vi-mp.vi-mp",
            "vonsek.americasm",
            "traidy2222.fastermp",
            "revivedmp.revived-mp",
            "tideopl.gottwoapples",
        ] {
            let e = entry(id).unwrap();
            assert!(!e.privacy.is_empty(), "{id} has no privacy block");
            assert!(e.privacy.iter().any(|s| s.what == What::Name), "{id}: name");
        }
        for e in &cat.projects {
            let items = items(e, &BTreeSet::new());
            // One item per `what`, each worded.
            for (i, item) in items.iter().enumerate() {
                assert!(!item.line.is_empty());
                assert!(
                    items[i + 1..].iter().all(|o| o.what != item.what),
                    "{}",
                    e.id
                );
            }
            for s in &e.privacy {
                if let Some(Switch::ConfigFile { path, .. }) = &s.switch {
                    let local = Path::new("L");
                    let roots = Roots {
                        local,
                        roaming: local,
                        build: Some(local),
                    };
                    assert!(
                        expand(path, roots.local, roots.roaming, None, roots.build).is_some(),
                        "{}: {path}",
                        e.id
                    );
                }
            }
        }
        let vimp = items(entry("vi-mp.vi-mp").unwrap(), &BTreeSet::new());
        let state = |what| vimp.iter().find(|i| i.what == what).map(|i| i.state);
        assert_eq!(state(What::Name), Some(ItemState::Set));
        assert_eq!(state(What::DiscordPresence), Some(ItemState::Off));
        assert_eq!(state(What::Address), Some(ItemState::On));
        let name = vimp.iter().find(|i| i.what == What::Name).unwrap();
        assert!(!name.can_allow && !name.allowed);
        let discord = vimp
            .iter()
            .find(|i| i.what == What::DiscordPresence)
            .unwrap();
        assert!(discord.can_allow && !discord.allowed);
        // Allowed by the player: on, and said so; the name can't be allowed.
        let allowed = BTreeSet::from([What::DiscordPresence, What::Name]);
        let vimp = items(entry("vi-mp.vi-mp").unwrap(), &allowed);
        let discord = vimp
            .iter()
            .find(|i| i.what == What::DiscordPresence)
            .unwrap();
        assert!(discord.allowed && discord.state == ItemState::On);
        assert_eq!(discord.line, "Discord status: allowed by you");
        let name = vimp.iter().find(|i| i.what == What::Name).unwrap();
        assert_eq!(name.state, ItemState::Set);
        assert!(!can_allow(entry("vi-mp.vi-mp").unwrap(), What::Name));
        assert!(!can_allow(entry("vi-mp.vi-mp").unwrap(), What::Address));
    }

    #[test]
    fn multiplayer_plan_for_vimp_has_name_and_switches() {
        let e = entry("vi-mp.vi-mp").unwrap();
        let root = Path::new("R");
        let roots = Roots {
            local: root,
            roaming: root,
            build: Some(root),
        };
        let none = BTreeSet::new();
        let p = plan(e, "Lucia", &roots, true, true, &none);
        let flags: Vec<String> = p
            .flags
            .iter()
            .map(|f| f.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            flags,
            [
                "--name",
                "Lucia",
                "--vimp",
                "log_upload=0",
                "--vimp",
                "log_upload_previous=0"
            ]
        );
        let commands: Vec<Vec<String>> = p
            .commands
            .iter()
            .map(|(_, a)| a.iter().map(|a| a.to_string_lossy().into_owned()).collect())
            .collect();
        assert!(commands.contains(&vec!["config".into(), "discord".into(), "off".into()]));
        assert!(p.off.contains(&What::DiscordPresence) && p.off.contains(&What::BugUpload));
        assert!(!p.off.contains(&What::Name));
        // Its own window (no arguments): no flags, and the log uploads are not said to be off.
        let window = plan(e, "Lucia", &roots, false, true, &none);
        assert!(window.flags.is_empty() && !window.off.contains(&What::BugUpload));
        // AmericasM: variables on the child; FasterMP: files in its data folder.
        let am = plan(
            entry("vonsek.americasm").unwrap(),
            "Lucia",
            &roots,
            true,
            true,
            &none,
        );
        assert!(am
            .env
            .contains(&("AMERICASM_NICKNAME".into(), "Lucia".into())));
        assert!(am
            .env
            .contains(&("AMERICASM_STEAM_PRESENCE".into(), "0".into())));
        assert!(am
            .env
            .contains(&("AMERICASM_DISCORD_PRESENCE".into(), "0".into())));
        let fm = plan(
            entry("traidy2222.fastermp").unwrap(),
            "Lucia",
            &roots,
            true,
            true,
            &none,
        );
        assert!(fm
            .files
            .iter()
            .any(|f| f.path.ends_with("larp/mods-data/sixm/name.txt") && f.value == "Lucia"));
        // Allowed by the player: that switch is skipped and said so; the name stays.
        let allowed = BTreeSet::from([What::DiscordPresence, What::Name]);
        let p = plan(e, "Lucia", &roots, true, true, &allowed);
        assert!(p.allowed == [What::DiscordPresence] && !p.off.contains(&What::DiscordPresence));
        assert!(p.commands.iter().all(|(w, _)| *w != What::DiscordPresence));
        assert!(p.flags.iter().any(|f| f == "--name"));
        assert!(p.applies_any());
    }

    #[test]
    fn multiplayer_config_files_are_edited_in_place() {
        assert_eq!(edited("", FileFormat::Text, None, None, "off"), "off");
        assert_eq!(
            edited(
                "# x\r\nconsent=ask\r\nlast_log_ts=1\r\n",
                FileFormat::Kv,
                None,
                Some("consent"),
                "no"
            ),
            "# x\r\nconsent=no\r\nlast_log_ts=1\r\n"
        );
        assert_eq!(
            edited(
                "[mp]\nplayer_name = Tide\nuse_tunnel = true\n[world]\nmode = shared\n",
                FileFormat::Ini,
                Some("mp"),
                Some("player_name"),
                "Lucia"
            ),
            "[mp]\nplayer_name = Lucia\nuse_tunnel = true\n[world]\nmode = shared\n"
        );
        assert_eq!(
            edited(
                "[world]\nmode = shared\n",
                FileFormat::Ini,
                Some("mp"),
                Some("player_name"),
                "Lucia"
            ),
            "[world]\nmode = shared\n\n[mp]\nplayer_name = Lucia\n"
        );
        assert_eq!(
            edited(
                "update_check = true\n\n[hosting]\nname = \"srv\"\n",
                FileFormat::Toml,
                None,
                Some("name"),
                "\"Lucia\""
            ),
            "update_check = true\nname = \"Lucia\"\n\n[hosting]\nname = \"srv\"\n"
        );
        // A backup once, before the first change; nothing made where the client keeps nothing.
        let root = std::env::temp_dir().join(format!("vil-mp-privacy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("bug-reports.txt");
        std::fs::write(&file, "consent=yes\n").unwrap();
        let edit = FileEdit {
            what: What::BugUpload,
            path: file.clone(),
            format: FileFormat::Kv,
            section: None,
            key: Some("consent".into()),
            value: "no".into(),
            create: false,
        };
        assert_eq!(apply_file(&edit), Ok(true));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "consent=no\n");
        let backup = root.join("bug-reports.txt.vilauncher-bak");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "consent=yes\n");
        std::fs::write(&file, "consent=yes\n").unwrap();
        apply_file(&edit).unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "consent=yes\n");
        let missing = FileEdit {
            path: root.join("none").join("x.txt"),
            ..edit.clone()
        };
        assert_eq!(apply_file(&missing), Ok(false));
        assert!(!root.join("none").exists());
        let made = FileEdit {
            path: root.join("made").join("name.txt"),
            format: FileFormat::Text,
            key: None,
            value: "Lucia".into(),
            create: true,
            ..edit
        };
        assert_eq!(apply_file(&made), Ok(true));
        assert_eq!(
            std::fs::read_to_string(root.join("made").join("name.txt")).unwrap(),
            "Lucia"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn multiplayer_streamer_mode_masks_addresses_and_folders() {
        let text = "Server 203.0.113.7:7788 and 198.51.100.2\n\
                    Host play.example.com:30120, v6 [2001:db8::1]:7788 and 2001:db8::5\n\
                    Your public address is 203.0.x.x\n\
                    Folder C:\\Games\\VODKA build\\larp.exe\n\
                    Log <private>\\AppData\\Local\\larp\\logs\n\
                    Home /home/alice/games\n\
                    Version 0.2.5 at 12:30:45, CheckId::Build";
        let m = mask(text);
        for gone in [
            "203.0.113.7",
            "198.51.100.2",
            "play.example.com",
            "2001:db8",
            "203.0.x.x",
            "Games",
            "AppData",
            "alice",
        ] {
            assert!(!m.contains(gone), "{gone} in {m}");
        }
        assert!(
            m.contains("Version 0.2.5 at 12:30:45, CheckId::Build"),
            "{m}"
        );
        assert!(m.contains("Server ••• and •••"), "{m}");
        assert!(m.contains("Home •••"), "{m}");
    }
}
