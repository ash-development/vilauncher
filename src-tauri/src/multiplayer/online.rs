//! "Play online with <build>" (docs/MULTIPLAYER.md, "Play online"): the checks for the chosen
//! build, the Join sheet that runs them for one server and starts the project's client, the
//! Fixes, the STUN network check, and what the client's log says after the game closed.
//!
//! Network checks run in background threads; the window reads their state through the view.
//! Nothing here moves a file without the player's press (`mp_fix`), and nothing sends a packet
//! to someone else's game port.

use super::*;
use std::net::{SocketAddr, TcpListener, ToSocketAddrs, UdpSocket};

// --- The window's shapes --------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum CheckId {
    Internet,
    GithubLimit,
    Lists,
    Build,
    Client,
    ClientVersion,
    Clash,
    Server,
    HostPort,
    HostFirewall,
    HostReachable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    Ok,
    Warn,
    Bad,
    Running,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum Fix {
    Retry,
    Install {
        project: String,
    },
    Update {
        project: String,
        to: Option<String>,
    },
    SetAside {
        project: String,
        repo: String,
    },
    PutBack {
        project: String,
        repo: String,
    },
    PickBuild,
    Firewall {
        project: String,
    },
    NetworkSettings,
    /// A join failed for a project the launcher turned switches off for: the window opens its
    /// privacy items (the launcher never loosens one by itself).
    ReviewPrivacy {
        project: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Check {
    pub id: CheckId,
    pub state: State,
    pub line: String,
    pub fix: Option<Fix>,
}

fn check(id: CheckId, state: State, line: impl Into<String>, fix: Option<Fix>) -> Check {
    Check {
        id,
        state,
        line: line.into(),
        fix,
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Setup {
    pub build: Option<String>,
    pub checks: Vec<Check>,
    pub checked_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum JoinState {
    Working,
    WaitingGame,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Problem {
    pub code: String,
    pub line: Option<String>,
    pub log_index: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct JoinView {
    pub project: String,
    pub address: Option<String>,
    pub server_name: Option<String>,
    pub state: JoinState,
    pub steps: Vec<Check>,
    pub hint: Option<String>,
    pub problem: Option<Problem>,
}

/// What the checks need from the launcher, taken while it is held.
#[derive(Clone, Debug, Default)]
pub(crate) struct Context {
    pub ws: PathBuf,
    pub game: PathBuf,
    pub builds: Vec<Build>,
    /// The build the player picked (`Saved::mp_build`), by repo.
    pub chosen: Option<String>,
    pub ask: ServersAsk,
    /// The name the player picked (`Saved::mp_name`); none: each join a random one.
    pub name: Option<String>,
    /// Streamer mode (`Saved::streamer_mode`): addresses and folders masked in details.
    pub streamer: bool,
    /// "What others can see" was read (`Saved::mp_public_ack`).
    pub public_ack: bool,
    /// What the player allowed clients to do, by project (`Saved::mp_privacy_allowed`).
    pub allowed: privacy::Allowed,
}

impl Context {
    /// The chosen build, else the first installed one any project runs on.
    pub(crate) fn build(&self) -> Option<&Build> {
        let chosen = self.chosen.as_deref().and_then(|repo| {
            self.builds
                .iter()
                .find(|b| b.repo.eq_ignore_ascii_case(repo))
        });
        chosen.or_else(|| {
            self.builds
                .iter()
                .find(|b| catalog().projects.iter().any(|e| runs_on(e, &b.runtime)))
        })
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

// --- Internet -------------------------------------------------------------------------------

/// What the one HTTPS call to GitHub gave.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Https {
    /// It answered (any HTTP status), in this time, with GitHub's limit headers.
    Answered {
        took: Duration,
        remaining: Option<u64>,
        reset: Option<u64>,
    },
    /// No answer: blocked, refused or timed out.
    Failed,
}

/// The internet check and the GitHub limit check from what was found: whether github.com and
/// any list host resolved, and the HTTPS call.
pub(crate) fn classify(github_dns: bool, any_dns: bool, https: &Https) -> (Check, Check) {
    let net = |state, line: String, fix| check(CheckId::Internet, state, line, fix);
    let skipped = check(
        CheckId::GithubLimit,
        State::Skipped,
        msg_str!("GitHub could not be asked."),
        None,
    );
    if !github_dns && !any_dns {
        return (
            net(
                State::Bad,
                msg_str!("This PC looks offline: no name could be looked up.").into(),
                Some(Fix::NetworkSettings),
            ),
            skipped,
        );
    }
    if !github_dns {
        return (
            net(
                State::Bad,
                msg_str!("github.com can't be looked up (DNS): check the network's DNS settings.")
                    .into(),
                Some(Fix::NetworkSettings),
            ),
            skipped,
        );
    }
    let Https::Answered {
        took,
        remaining,
        reset,
    } = https
    else {
        return (
            net(
                State::Bad,
                msg_str!("HTTPS to GitHub is blocked: an antivirus, firewall or proxy may be stopping it.")
                    .into(),
                Some(Fix::Retry),
            ),
            skipped,
        );
    };
    let internet = if *took > Duration::from_secs(3) {
        let secs = took.as_secs();
        net(
            State::Warn,
            msg!("The internet is slow here: GitHub took {secs} s to answer."),
            Some(Fix::Retry),
        )
    } else {
        net(State::Ok, msg_str!("Online.").into(), None)
    };
    let limit = match (remaining, reset) {
        (Some(0), reset) => {
            let at = reset
                .and_then(crate::platform::local_time)
                .unwrap_or_else(|| "?".into());
            check(
                CheckId::GithubLimit,
                State::Warn,
                msg!("GitHub's limit for this network is used up: downloads wait until {at}."),
                None,
            )
        }
        _ => check(
            CheckId::GithubLimit,
            State::Ok,
            msg_str!("GitHub answers downloads."),
            None,
        ),
    };
    (internet, limit)
}

fn resolves(host: &str) -> bool {
    (host, 443)
        .to_socket_addrs()
        .is_ok_and(|mut a| a.next().is_some())
}

fn ask_github() -> Https {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .user_agent(crate::brand::USER_AGENT)
        .build();
    let started = Instant::now();
    let headers = |r: &ureq::Response| {
        let num = |name: &str| r.header(name).and_then(|v| v.trim().parse::<u64>().ok());
        (num("x-ratelimit-remaining"), num("x-ratelimit-reset"))
    };
    match agent.get("https://api.github.com/rate_limit").call() {
        Ok(r) | Err(ureq::Error::Status(_, r)) => {
            let (remaining, reset) = headers(&r);
            Https::Answered {
                took: started.elapsed(),
                remaining,
                reset,
            }
        }
        Err(_) => Https::Failed,
    }
}

fn list_hosts() -> Vec<String> {
    catalog()
        .projects
        .iter()
        .filter_map(|e| {
            url::Url::parse(&e.list.as_ref()?.url)
                .ok()?
                .host_str()
                .map(str::to_owned)
        })
        .collect()
}

fn internet_now() -> (Check, Check) {
    let github = resolves("github.com");
    let any = github || list_hosts().iter().any(|h| resolves(h));
    let https = if github { ask_github() } else { Https::Failed };
    classify(github, any, &https)
}

/// The lists check from the browser's results.
pub(crate) fn lists_check(lists: &[ListState]) -> Check {
    let failed: Vec<&str> = lists
        .iter()
        .filter(|l| !l.ok)
        .map(|l| l.name.as_str())
        .collect();
    if lists.is_empty() {
        check(
            CheckId::Lists,
            State::Skipped,
            msg_str!("Not checked yet."),
            None,
        )
    } else if failed.is_empty() {
        check(
            CheckId::Lists,
            State::Ok,
            msg_str!("Every server list answered."),
            None,
        )
    } else if failed.len() == lists.len() {
        check(
            CheckId::Lists,
            State::Bad,
            msg_str!("No server list answered."),
            Some(Fix::Retry),
        )
    } else {
        let names = failed.join(", ");
        check(
            CheckId::Lists,
            State::Warn,
            msg!("These server lists did not answer: {names}. The others work."),
            Some(Fix::Retry),
        )
    }
}

// --- The setup checks -----------------------------------------------------------------------

#[derive(Clone, Default)]
struct Net {
    internet: Option<Check>,
    github: Option<Check>,
    lists: Option<Check>,
    reachable: Option<Check>,
    running: bool,
    reachable_running: bool,
    checked_at: Option<u64>,
}

fn net() -> &'static Mutex<Net> {
    static NET: OnceLock<Mutex<Net>> = OnceLock::new();
    NET.get_or_init(|| Mutex::new(Net::default()))
}

fn pending(id: CheckId, running: bool) -> Check {
    if running {
        check(id, State::Running, msg_str!("Checking…"), None)
    } else {
        check(id, State::Skipped, msg_str!("Not checked yet."), None)
    }
}

/// Runs the network checks (internet, GitHub, the lists) in the background.
pub(crate) fn check_start(ctx: &Context, again: bool, changed: Changed) {
    {
        let mut n = net().lock().unwrap();
        if n.running || (!again && n.checked_at.is_some()) || cfg!(test) {
            return;
        }
        n.running = true;
    }
    let ask = ctx.ask.clone();
    std::thread::spawn(move || {
        let (internet, github) = internet_now();
        let lists = lists_check(&servers(&ask, again).lists);
        {
            let mut n = net().lock().unwrap();
            n.internet = Some(internet);
            n.github = Some(github);
            n.lists = Some(lists);
            n.running = false;
            n.checked_at = Some(now());
        }
        changed();
    });
}

fn build_check(ctx: &Context) -> Check {
    let Some(b) = ctx.build() else {
        return check(
            CheckId::Build,
            State::Bad,
            msg_str!("Install a build that a multiplayer project runs on, then pick it here."),
            Some(Fix::PickBuild),
        );
    };
    let name = &b.name;
    let any = catalog().projects.iter().any(|e| runs_on(e, &b.runtime));
    if any {
        check(
            CheckId::Build,
            State::Ok,
            msg!("{name} is installed."),
            None,
        )
    } else {
        check(
            CheckId::Build,
            State::Warn,
            msg!("No multiplayer project says it runs on {name}: pick another build."),
            Some(Fix::PickBuild),
        )
    }
}

/// The clash check for a build: two projects' clients in its mods folders, or files set aside.
/// Before a join: a clash, or another client in the mods folder that the joining one, put
/// there next, would fight.
fn join_clash_check(e: &Entry, b: &Build, local: &Path) -> Check {
    let c = clash_check(b, local);
    if c.state == State::Bad {
        return c;
    }
    if let Some(other) = clients_in(b, local).into_iter().find(|o| o.id != e.id) {
        let other_name = &other.name;
        let name = &e.name;
        let build = &b.name;
        return check(
            CheckId::Clash,
            State::Bad,
            msg!("{other_name} is in {build}'s mods folder and would fight {name}. Set it aside first."),
            Some(Fix::SetAside {
                project: other.id.clone(),
                repo: b.repo.clone(),
            }),
        );
    }
    c
}

fn clash_check(b: &Build, local: &Path) -> Check {
    if let Some(c) = clashes_in(std::slice::from_ref(b), local)
        .into_iter()
        .next()
    {
        let names = c.projects.join(", ");
        let name = &b.name;
        // The fix sets aside the second one found; the player can pick the other on its page.
        let other = catalog()
            .projects
            .iter()
            .find(|e| c.projects.get(1).is_some_and(|n| *n == e.name))
            .map(|e| e.id.clone())
            .unwrap_or_default();
        return check(
            CheckId::Clash,
            State::Bad,
            msg!("{names} are all in {name}'s mods folder and fight each other. Set one aside."),
            Some(Fix::SetAside {
                project: other,
                repo: b.repo.clone(),
            }),
        );
    }
    if let Some(id) = set_aside_in(b, local).into_iter().next() {
        let project = entry(&id)
            .map(|e| e.name.clone())
            .unwrap_or_else(|_| id.clone());
        return check(
            CheckId::Clash,
            State::Ok,
            msg!("{project} is set aside for this build."),
            Some(Fix::PutBack {
                project: id,
                repo: b.repo.clone(),
            }),
        );
    }
    check(
        CheckId::Clash,
        State::Ok,
        msg_str!("Only one multiplayer client is in this build's mods folder."),
        None,
    )
}

/// The port is free on this PC (bound and let go at once), for its protocol.
pub(crate) fn port_free(port: u16, proto: &str) -> bool {
    let at = SocketAddr::from(([0, 0, 0, 0], port));
    if proto == "tcp" {
        TcpListener::bind(at).is_ok()
    } else {
        UdpSocket::bind(at).is_ok()
    }
}

fn rule_name(e: &Entry) -> String {
    format!("VILauncher {} server", e.name)
}

/// What Windows Firewall does for a server program, from every enabled inbound allow rule that
/// names it (the launcher's own, and the ones Windows' "Allow access" prompt makes, often for
/// public networks too), and the category of the networks this PC is on.
#[derive(Debug, Default, PartialEq)]
struct Firewall {
    home: bool,
    public: bool,
    /// Every network this PC is on is set to Public in Windows.
    on_public_network: bool,
}

/// A path in a single-quoted PowerShell string.
fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// Read with PowerShell's firewall objects, not `netsh`, whose labels are in the Windows
/// language. None when they can't be read.
fn firewall_of(program: &Path) -> Option<Firewall> {
    let script = format!(
        "$r = @(Get-NetFirewallApplicationFilter -Program {} -ErrorAction SilentlyContinue \
         | Get-NetFirewallRule | Where-Object {{ $_.Enabled -eq 'True' -and $_.Direction -eq \
         'Inbound' -and $_.Action -eq 'Allow' }} | ForEach-Object {{ [string]$_.Profile }}); \
         $n = @(Get-NetConnectionProfile -ErrorAction SilentlyContinue | ForEach-Object \
         {{ [string]$_.NetworkCategory }}); \
         ConvertTo-Json -Compress @{{ profiles = $r; networks = $n }}",
        ps_quote(&program.display().to_string())
    );
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    crate::hide_window(&mut c);
    let out = c.output().ok().filter(|o| o.status.success())?;
    firewall_from_json(&String::from_utf8_lossy(&out.stdout))
}

fn firewall_from_json(text: &str) -> Option<Firewall> {
    let v: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let list = |key: &str| -> Vec<String> {
        match &v[key] {
            serde_json::Value::Array(a) => a
                .iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect(),
            serde_json::Value::String(one) => vec![one.clone()],
            _ => Vec::new(),
        }
    };
    let mut f = Firewall::default();
    for profile in list("profiles") {
        // "Any", "Public", "Private", "Domain" or several: "Private, Public".
        let p = profile.to_ascii_lowercase();
        f.home |= p.contains("any") || p.contains("private");
        f.public |= p.contains("any") || p.contains("public");
    }
    let networks = list("networks");
    f.on_public_network =
        !networks.is_empty() && networks.iter().all(|n| n.eq_ignore_ascii_case("public"));
    Some(f)
}

/// The server program a firewall rule names, when it is downloaded.
fn server_program(e: &Entry, ws: &Path) -> Option<PathBuf> {
    let spec = server_here(e)?;
    let name = spec.program.get(std::env::consts::OS)?;
    find_file(&server_home(e, ws), name)
}

/// The firewall line of a hosting check.
fn firewall_check(e: &Entry, f: Option<Firewall>) -> Check {
    let name = &e.name;
    let fix = Some(Fix::Firewall {
        project: e.id.clone(),
    });
    match f {
        None => check(
            CheckId::HostFirewall,
            State::Skipped,
            msg!("Could not read Windows Firewall's rules for the {name} server."),
            None,
        ),
        Some(f) if f.public => check(
            CheckId::HostFirewall,
            State::Warn,
            msg!("Windows Firewall lets the {name} server in on public networks too: on public Wi-Fi, others there could reach it."),
            fix,
        ),
        Some(f) if !f.home => check(
            CheckId::HostFirewall,
            State::Warn,
            msg!("Windows Firewall has no rule letting the {name} server in: players in your home may not reach it."),
            fix,
        ),
        Some(f) if f.on_public_network => check(
            CheckId::HostFirewall,
            State::Warn,
            msg!("Your network is set to Public in Windows, so players in your home can't reach the {name} server: set it to Private in Windows Settings."),
            Some(Fix::NetworkSettings),
        ),
        Some(_) => check(
            CheckId::HostFirewall,
            State::Ok,
            msg!("Windows Firewall lets the {name} server in on home networks only."),
            None,
        ),
    }
}

/// The hosting checks for every server the player downloaded.
fn host_checks(ctx: &Context) -> Vec<Check> {
    let running = running_servers();
    let mut out = Vec::new();
    for e in &catalog().projects {
        let Some(spec) = server_here(e) else {
            continue;
        };
        if server_tag(e, &ctx.ws).is_none() {
            continue;
        }
        let name = &e.name;
        let ours = running.iter().any(|(id, _)| *id == e.id);
        for p in &spec.ports {
            let (port, proto) = (p.port, p.proto.to_ascii_uppercase());
            out.push(if ours {
                check(
                    CheckId::HostPort,
                    State::Ok,
                    msg!("Your {name} server is running on {proto} {port}."),
                    None,
                )
            } else if port_free(p.port, &p.proto) {
                check(
                    CheckId::HostPort,
                    State::Ok,
                    msg!("{proto} {port} is free for the {name} server."),
                    None,
                )
            } else {
                check(
                    CheckId::HostPort,
                    State::Bad,
                    msg!("{proto} {port} is in use by another program: close it before starting the {name} server."),
                    Some(Fix::Retry),
                )
            });
        }
        if cfg!(windows) && !cfg!(test) {
            let f = server_program(e, &ctx.ws).and_then(|p| firewall_of(&p));
            out.push(firewall_check(e, f));
        }
    }
    out
}

/// The checks for the setup line, as they are now.
pub(crate) fn setup_view(ctx: &Context) -> Setup {
    let n = net().lock().unwrap().clone();
    let mut checks = vec![
        n.internet
            .clone()
            .unwrap_or_else(|| pending(CheckId::Internet, n.running)),
        n.github
            .clone()
            .unwrap_or_else(|| pending(CheckId::GithubLimit, n.running)),
        n.lists
            .clone()
            .unwrap_or_else(|| pending(CheckId::Lists, n.running)),
        build_check(ctx),
    ];
    if let Some(b) = ctx.build() {
        checks.push(clash_check(b, &crate::brand::local_base()));
    }
    checks.extend(host_checks(ctx));
    checks.push(n.reachable.clone().unwrap_or_else(|| {
        if n.reachable_running {
            pending(CheckId::HostReachable, true)
        } else {
            check(
                CheckId::HostReachable,
                State::Skipped,
                msg_str!(
                    "Press Check my network to see whether friends can reach a server you host."
                ),
                None,
            )
        }
    }));
    Setup {
        build: ctx.build().map(|b| b.repo.clone()),
        checks,
        checked_at: n.checked_at,
    }
}

// --- STUN (RFC 5389): the public address, and whether the NAT keeps the port ----------------

const MAGIC: u32 = 0x2112_A442;

/// A Binding request with this transaction id.
pub(crate) fn stun_request(id: &[u8; 12]) -> [u8; 20] {
    let mut m = [0u8; 20];
    m[0..2].copy_from_slice(&0x0001u16.to_be_bytes());
    // Length 0: no attributes.
    m[4..8].copy_from_slice(&MAGIC.to_be_bytes());
    m[8..20].copy_from_slice(id);
    m
}

/// The mapped IPv4 address in a Binding success response for `id` (XOR-MAPPED-ADDRESS, else
/// MAPPED-ADDRESS).
pub(crate) fn stun_response(m: &[u8], id: &[u8; 12]) -> Option<SocketAddr> {
    if m.len() < 20
        || m[0..2] != [0x01, 0x01]
        || m[4..8] != MAGIC.to_be_bytes()
        || m[8..20] != id[..]
    {
        return None;
    }
    let len = u16::from_be_bytes([m[2], m[3]]) as usize;
    let body = m.get(20..20 + len)?;
    let (mut i, mut plain) = (0, None);
    while i + 4 <= body.len() {
        let kind = u16::from_be_bytes([body[i], body[i + 1]]);
        let alen = u16::from_be_bytes([body[i + 2], body[i + 3]]) as usize;
        let v = body.get(i + 4..i + 4 + alen)?;
        if (kind == 0x0020 || kind == 0x0001) && alen >= 8 && v[1] == 0x01 {
            let mut port = u16::from_be_bytes([v[2], v[3]]);
            let mut ip = u32::from_be_bytes([v[4], v[5], v[6], v[7]]);
            if kind == 0x0020 {
                port ^= (MAGIC >> 16) as u16;
                ip ^= MAGIC;
                return Some(SocketAddr::from((ip.to_be_bytes(), port)));
            }
            plain = Some(SocketAddr::from((ip.to_be_bytes(), port)));
        }
        i += 4 + alen.div_ceil(4) * 4;
    }
    plain
}

fn stun_ask(socket: &UdpSocket, server: &str) -> Option<SocketAddr> {
    use ring::rand::{SecureRandom, SystemRandom};
    let to = server.to_socket_addrs().ok()?.find(SocketAddr::is_ipv4)?;
    let mut id = [0u8; 12];
    SystemRandom::new().fill(&mut id).ok()?;
    for _ in 0..2 {
        socket.send_to(&stun_request(&id), to).ok()?;
        let mut buf = [0u8; 512];
        while let Ok((n, from)) = socket.recv_from(&mut buf) {
            if from == to {
                if let Some(mapped) = stun_response(&buf[..n], &id) {
                    return Some(mapped);
                }
            }
        }
    }
    None
}

/// The public address with its last two parts hidden, for lines and logs.
pub(crate) fn masked(ip: std::net::IpAddr) -> String {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let o = v4.octets();
            format!("{}.{}.x.x", o[0], o[1])
        }
        std::net::IpAddr::V6(_) => "IPv6".into(),
    }
}

/// The reachable line from two STUN answers from one socket.
pub(crate) fn reachable_check(
    first: Option<SocketAddr>,
    second: Option<SocketAddr>,
    port: Option<u16>,
) -> Check {
    let port = port.map_or_else(|| "?".to_owned(), |p| p.to_string());
    match (first, second) {
        (Some(a), Some(b)) if a.port() == b.port() => {
            let ip = masked(a.ip());
            check(
                CheckId::HostReachable,
                State::Ok,
                msg!("Your public address is {ip} and your network keeps ports: friends can likely join once you forward or allow UDP {port}."),
                None,
            )
        }
        (Some(a), Some(_)) => {
            let ip = masked(a.ip());
            check(
                CheckId::HostReachable,
                State::Warn,
                msg!("Your public address is {ip}, but your network changes ports (strict NAT): friends outside your home may not reach you. Use the project's relay or tunnel if it has one."),
                None,
            )
        }
        _ => check(
            CheckId::HostReachable,
            State::Bad,
            msg_str!("The network check got no answer: UDP may be blocked on this network."),
            Some(Fix::Retry),
        ),
    }
}

/// "Check my network": two STUN requests from one socket, in the background.
pub(crate) fn net_check(changed: Changed) {
    {
        let mut n = net().lock().unwrap();
        if n.reachable_running || cfg!(test) {
            return;
        }
        n.reachable_running = true;
        n.reachable = None;
    }
    // The port the player would host on: the first downloaded server's, else none.
    let port = catalog()
        .projects
        .iter()
        .filter_map(server_here)
        .find_map(|s| s.ports.iter().find(|p| p.proto == "udp").map(|p| p.port));
    std::thread::spawn(move || {
        let result = UdpSocket::bind("0.0.0.0:0").ok().map(|socket| {
            let _ = socket.set_read_timeout(Some(Duration::from_secs(2)));
            (
                stun_ask(&socket, "stun.l.google.com:19302"),
                stun_ask(&socket, "stun1.l.google.com:19302"),
            )
        });
        let (a, b) = result.unwrap_or((None, None));
        let mut n = net().lock().unwrap();
        n.reachable = Some(reachable_check(a, b, port));
        n.reachable_running = false;
        drop(n);
        changed();
    });
}

// --- Set aside / put back -------------------------------------------------------------------

const OFF: &str = ".vilauncher-off";

#[derive(Debug, Default, Deserialize, Serialize)]
struct Manifest {
    project: String,
    files: Vec<String>,
}

/// The projects whose files are set aside in the build's mods folders.
fn set_aside_in(b: &Build, local: &Path) -> Vec<String> {
    let mut ids: Vec<String> = mods_folders(b, local)
        .iter()
        .flat_map(|m| {
            std::fs::read_dir(m.join(OFF))
                .into_iter()
                .flatten()
                .flatten()
        })
        .filter(|d| d.path().join("manifest.json").is_file())
        .map(|d| d.file_name().to_string_lossy().into_owned())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Moves only the project's client files out of each mods folder the build reads into
/// `<mods>\.vilauncher-off\<id>\`, with a manifest. Nothing else is touched.
pub(crate) fn set_aside(e: &Entry, b: &Build, local: &Path) -> Result<usize, String> {
    let mut moved = 0;
    for mods in mods_folders(b, local) {
        let files: Vec<String> = std::fs::read_dir(&mods)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .filter(|n| e.client_files.iter().any(|p| glob_match(p, n)))
            .collect();
        if files.is_empty() {
            continue;
        }
        let off = mods.join(OFF).join(&e.id);
        std::fs::create_dir_all(&off).map_err(|err| err.to_string())?;
        let manifest_path = off.join("manifest.json");
        let mut manifest: Manifest = std::fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        manifest.project = e.id.clone();
        for name in files {
            if off.join(&name).exists() {
                return Err(msg!("{name} is already set aside: put it back first."));
            }
            std::fs::rename(mods.join(&name), off.join(&name)).map_err(|err| err.to_string())?;
            if !manifest.files.contains(&name) {
                manifest.files.push(name);
            }
            moved += 1;
            let text = serde_json::to_string_pretty(&manifest).unwrap_or_default();
            std::fs::write(&manifest_path, text).map_err(|err| err.to_string())?;
        }
    }
    Ok(moved)
}

/// Moves the files in each manifest back; a file already there again is never overwritten.
pub(crate) fn put_back(e: &Entry, b: &Build, local: &Path) -> Result<usize, String> {
    let mut moved = 0;
    for mods in mods_folders(b, local) {
        let off = mods.join(OFF).join(&e.id);
        let Some(manifest) = std::fs::read_to_string(off.join("manifest.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Manifest>(&t).ok())
        else {
            continue;
        };
        let mut kept = Vec::new();
        for name in manifest.files {
            // Names from the manifest are plain file names only.
            if file_name(&name).is_err() || !off.join(&name).is_file() {
                continue;
            }
            if mods.join(&name).exists() {
                kept.push(name);
                continue;
            }
            std::fs::rename(off.join(&name), mods.join(&name)).map_err(|err| err.to_string())?;
            moved += 1;
        }
        if kept.is_empty() {
            let _ = std::fs::remove_dir_all(&off);
        } else {
            let names = kept.join(", ");
            let left = Manifest {
                project: e.id.clone(),
                files: kept,
            };
            let _ = std::fs::write(
                off.join("manifest.json"),
                serde_json::to_string_pretty(&left).unwrap_or_default(),
            );
            return Err(msg!(
                "{names} is in the mods folder again, so it was left set aside."
            ));
        }
    }
    Ok(moved)
}

// --- Problems in a client's log -------------------------------------------------------------

const PROBLEMS: &str = include_str!("../../multiplayer/problems.json");

#[derive(Debug, Deserialize)]
pub(crate) struct Pattern {
    pub regex: String,
    pub code: String,
    /// A line copied from the client's source that the pattern must match (tests).
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub test: String,
}

pub(crate) fn problems() -> &'static BTreeMap<String, Vec<Pattern>> {
    static PARSED: OnceLock<BTreeMap<String, Vec<Pattern>>> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(PROBLEMS).unwrap_or_default())
}

/// The first known problem in `lines` (newest first), else the last line that looks like an
/// error as `unknown`; None when nothing looks wrong.
pub(crate) fn find_problem(project: &str, lines: &[String]) -> Option<(String, String)> {
    let patterns: Vec<(regex::Regex, &str)> = problems()
        .get(project)
        .into_iter()
        .flatten()
        .filter_map(|p| Some((regex::Regex::new(&p.regex).ok()?, p.code.as_str())))
        .collect();
    for line in lines.iter().rev() {
        if let Some((_, code)) = patterns.iter().find(|(re, _)| re.is_match(line)) {
            return Some(((*code).to_owned(), line.clone()));
        }
    }
    lines
        .iter()
        .rev()
        .find(|l| looks_like_error(l))
        .map(|l| ("unknown".to_owned(), l.clone()))
}

/// A line naming an error, but not a count of none (`failed=[]`, `errors=0`, `error: none`).
fn looks_like_error(line: &str) -> bool {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(
            r"(?i)\b(errors?|failed|failures?|fatal|panic|exception)\b(\s*[=:]\s*(\[\s*\]|\{\s*\}|0\b|none\b|false\b|no\b))?",
        )
        .unwrap()
    });
    re.captures_iter(line).any(|c| c.get(2).is_none())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A file Windows Security quarantined from the build or the client since the join started:
/// the threat's name and the file. The game then waits on a load screen with no error of its own.
fn quarantined(folders: &[PathBuf], since: u64) -> Option<(String, PathBuf)> {
    if !cfg!(windows) || folders.is_empty() {
        return None;
    }
    // Reading detections needs no administrator. Old ones (before `since`) are left out.
    let script = format!(
        "@(Get-MpThreatDetection -ErrorAction SilentlyContinue | Where-Object {{ \
         ([DateTimeOffset]$_.InitialDetectionTime).ToUnixTimeSeconds() -ge {since} }} | \
         ForEach-Object {{ @{{ name = [string](Get-MpThreat -ThreatID $_.ThreatID \
         -ErrorAction SilentlyContinue).ThreatName; files = @($_.Resources) }} }}) | \
         ConvertTo-Json -Compress -Depth 3"
    );
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    crate::hide_window(&mut c);
    let out = c.output().ok().filter(|o| o.status.success())?;
    quarantined_from_json(&String::from_utf8_lossy(&out.stdout), folders)
}

/// Reads `Get-MpThreatDetection`'s list (one object or an array; files as `file:_<path>`) and
/// keeps the first file under one of `folders`.
fn quarantined_from_json(text: &str, folders: &[PathBuf]) -> Option<(String, PathBuf)> {
    let v: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let items = match v {
        serde_json::Value::Array(a) => a,
        one @ serde_json::Value::Object(_) => vec![one],
        _ => return None,
    };
    let under = |file: &Path| {
        let f = file.to_string_lossy().to_lowercase().replace('/', "\\");
        folders.iter().any(|d| {
            let d = d.to_string_lossy().to_lowercase().replace('/', "\\");
            let d = d.trim_end_matches('\\');
            f.starts_with(&format!("{d}\\"))
        })
    };
    for item in items {
        let name = item["name"].as_str().unwrap_or_default().to_owned();
        let files: Vec<&str> = match &item["files"] {
            serde_json::Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect(),
            serde_json::Value::String(one) => vec![one.as_str()],
            _ => Vec::new(),
        };
        for f in files {
            let path = PathBuf::from(f.strip_prefix("file:_").unwrap_or(f));
            if under(&path) {
                return Some((name, path));
            }
        }
    }
    None
}

/// Says on the join sheet that Windows Security took a file, once; true when it did.
fn note_quarantine(ctx: &Context, e: &Entry, changed: &Changed) -> bool {
    let (folders, since) = {
        let j = joining().lock().unwrap();
        let Some(j) = j.as_ref() else { return false };
        if j.view
            .problem
            .as_ref()
            .is_some_and(|p| p.code == "quarantined")
        {
            return true;
        }
        let folders: Vec<PathBuf> = j
            .build_dir
            .iter()
            .cloned()
            .chain([home(&ctx.ws, &e.id)])
            .collect();
        (folders, j.since)
    };
    let Some((threat, file)) = quarantined(&folders, since) else {
        return false;
    };
    let private = crate::report::private_text(&ctx.ws, [ctx.game.display().to_string()]);
    let name = file
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let line = crate::report::scrub(&format!("{name}: {threat}"), &private);
    if let Ok(mut log) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(join_log(&ctx.ws, &e.id))
    {
        use std::io::Write;
        let _ = writeln!(log, "Windows Security quarantined {name} ({threat}).");
    }
    if let Some(j) = joining().lock().unwrap().as_mut() {
        j.view.problem = Some(Problem {
            code: "quarantined".into(),
            line: Some(line),
            log_index: None,
        });
    }
    changed();
    true
}

/// The folder the game's program is in (the game setting may name the program or its folder).
fn game_folder(game: &Path) -> Option<PathBuf> {
    if game.as_os_str().is_empty() {
        None
    } else if game.is_file() {
        game.parent().map(Path::to_path_buf)
    } else {
        Some(game.to_path_buf())
    }
}

fn tail(path: &Path, count: usize) -> Vec<String> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].to_vec()
}

/// A folder's newest file (a log folder such as `bin\GotTwoApples`).
fn newest_in(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        .filter(|f| {
            f.file_name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".log")
        })
        .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok())
        .map(|f| f.path())
}

pub(crate) fn join_log(ws: &Path, id: &str) -> PathBuf {
    ws.join("logs").join(format!("mp-{id}-join.log"))
}

/// What went wrong, from the join log and the project's documented client logs.
fn problem_after(e: &Entry, ctx: &Context, private: &[String]) -> Option<Problem> {
    let inputs = Inputs {
        ws: &ctx.ws,
        game: &ctx.game,
        keystone: false,
        builds: &ctx.builds,
        on: &BTreeMap::new(),
    };
    let mut sources: Vec<(Option<usize>, PathBuf)> = vec![(None, join_log(&ctx.ws, &e.id))];
    for (index, (name, _, path)) in logs_of(e, &inputs).into_iter().enumerate() {
        let Some(path) = path else { continue };
        if name == "server" {
            continue;
        }
        let file = if path.is_dir() {
            newest_in(&path)
        } else {
            Some(path)
        };
        if let Some(file) = file {
            sources.push((Some(index), file));
        }
    }
    let mut unknown = None;
    for (index, file) in sources {
        let lines = tail(&file, 2000);
        if let Some((code, line)) = find_problem(&e.id, &lines) {
            let p = Problem {
                code,
                line: Some(crate::report::scrub(&line, private)),
                log_index: index,
            };
            if p.code != "unknown" {
                return Some(p);
            }
            unknown.get_or_insert(p);
        }
    }
    unknown
}

// --- Join -----------------------------------------------------------------------------------

struct Joining {
    view: JoinView,
    child: Option<Child>,
    /// The launcher turned something off for this join: a failure offers to review it.
    privacy_applied: bool,
    /// A VI-MP join under a name the launcher made up: the build folder and that name, so what
    /// VI-MP keeps per name is cleared once the game closes (`forget_random_vimp`).
    random_vimp: Option<(PathBuf, String)>,
    /// The build's folder: some clients (AmericasM) exit once the game is up, so the join waits
    /// for the programs running from there and from the game's folder too.
    build_dir: Option<PathBuf>,
    /// When the join started, in seconds since 1970: Windows Security finds after it count.
    since: u64,
}

fn joining() -> &'static Mutex<Option<Joining>> {
    static JOIN: Mutex<Option<Joining>> = Mutex::new(None);
    &JOIN
}

pub(crate) fn join_view() -> Option<JoinView> {
    joining().lock().unwrap().as_ref().map(|j| j.view.clone())
}

pub(crate) fn join_close() {
    // The game the sheet started keeps running: only the sheet closes.
    *joining().lock().unwrap() = None;
}

fn step(changed: &Changed, c: Check) -> bool {
    let bad = c.state == State::Bad;
    if let Some(j) = joining().lock().unwrap().as_mut() {
        j.view.steps.retain(|s| s.id != c.id);
        j.view.steps.push(c);
        if bad {
            j.view.state = JoinState::Failed;
        }
    }
    changed();
    !bad
}

/// Adds a line to the sheet, next to any of the same id (privacy lines, the start's failure).
fn note(changed: &Changed, c: Check) -> bool {
    let bad = c.state == State::Bad;
    if let Some(j) = joining().lock().unwrap().as_mut() {
        j.view.steps.push(c);
        if bad {
            j.view.state = JoinState::Failed;
        }
    }
    changed();
    !bad
}

/// The name a join passes (and whether it is random) and the client's own off-switches for it
/// (docs/MULTIPLAYER.md, "Privacy and streamer mode").
fn privacy_plan(
    e: &Entry,
    ctx: &Context,
    b: &Build,
    address: Option<&str>,
) -> (String, bool, privacy::Plan) {
    let (name, random) = privacy::join_name(ctx.name.as_deref());
    let (args, _) = start_args(e, b, &ctx.game, address);
    // The project's own CLI program: it takes the flags (when it starts the game with
    // arguments) and runs the config commands.
    let has_tool = tool_name(e).is_some();
    let flags_apply = has_tool && !args.is_empty();
    let (local, roaming) = (crate::brand::local_base(), crate::brand::roaming_base());
    let roots = privacy::Roots {
        local: &local,
        roaming: &roaming,
        build: Some(&b.folder),
    };
    let none = BTreeSet::new();
    let allowed = ctx.allowed.get(&e.id).unwrap_or(&none);
    let plan = privacy::plan(e, &name, &roots, flags_apply, has_tool, allowed);
    (name, random, plan)
}

/// Applies [`privacy_plan`] before the start, each switch a line. None: one could not be
/// applied, and nothing starts.
fn privacy_steps(
    e: &Entry,
    ctx: &Context,
    b: &Build,
    address: Option<&str>,
    changed: &Changed,
) -> Option<privacy::Plan> {
    let (name, random, plan) = privacy_plan(e, ctx, b, address);
    note(
        changed,
        check(
            CheckId::Client,
            State::Ok,
            privacy::name_line(&name, random),
            None,
        ),
    );
    let failed = |what, error: String| {
        note(
            changed,
            check(
                CheckId::Client,
                State::Bad,
                privacy::failed_line(what, &error),
                Some(Fix::Retry),
            ),
        );
        None
    };
    if !plan.commands.is_empty() {
        let Some(program) = tool(e, &ctx.ws) else {
            return failed(
                plan.commands[0].0,
                msg_str!("Install the client first.").into(),
            );
        };
        for (what, args) in &plan.commands {
            match run_logged(&program, args, &ctx.ws, &e.id) {
                Ok(0) => {}
                Ok(code) => return failed(*what, msg!("exit code {code}")),
                Err(error) => return failed(*what, error),
            }
        }
    }
    for f in &plan.files {
        if let Err(error) = privacy::apply_file(f) {
            return failed(f.what, error);
        }
    }
    for what in &plan.off {
        note(
            changed,
            check(CheckId::Client, State::Ok, privacy::off_line(*what), None),
        );
    }
    for what in &plan.allowed {
        note(
            changed,
            check(
                CheckId::Client,
                State::Warn,
                privacy::allowed_line(*what),
                None,
            ),
        );
    }
    if let Some(j) = joining().lock().unwrap().as_mut() {
        j.privacy_applied = plan.applies_any();
        if random && e.id == "vi-mp.vi-mp" {
            j.random_vimp = Some((b.folder.clone(), name.clone()));
        }
    }
    Some(plan)
}

/// The fix of a failed start: review the privacy items when the launcher turned some off.
fn failed_fix(e: &Entry) -> Fix {
    let applied = joining()
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|j| j.privacy_applied);
    if applied {
        Fix::ReviewPrivacy {
            project: e.id.clone(),
        }
    } else {
        Fix::Retry
    }
}

fn set_hint(hint: Option<String>) {
    if let Some(j) = joining().lock().unwrap().as_mut() {
        j.view.hint = hint;
    }
}

/// The server's version from the browser's last read, when the list gives one.
fn listed(project: &str, address: &str, ask: &ServersAsk) -> Option<ServerEntry> {
    servers(ask, false)
        .servers
        .into_iter()
        .find(|s| s.project == project && s.address.eq_ignore_ascii_case(address))
}

/// Starts the Join sheet for a server (or just the client, without an address).
pub(crate) fn join_start(
    ctx: Context,
    project: &str,
    address: Option<String>,
    server_name: Option<String>,
    changed: Changed,
) -> Result<(), String> {
    let e = entry(project)?;
    let address = normal_address(address)?;
    {
        let mut j = joining().lock().unwrap();
        if j.as_ref()
            .is_some_and(|j| matches!(j.view.state, JoinState::Working | JoinState::WaitingGame))
        {
            return Err(msg_str!("A join is already running: close it first.").into());
        }
        *j = Some(Joining {
            view: JoinView {
                project: e.id.clone(),
                address: address.clone(),
                server_name: server_name.map(|n| plain(&n, 80)),
                state: JoinState::Working,
                steps: Vec::new(),
                hint: None,
                problem: None,
            },
            child: None,
            privacy_applied: false,
            random_vimp: None,
            build_dir: None,
            since: now_secs(),
        });
    }
    // Each join starts its own log.
    let _ = std::fs::remove_file(join_log(&ctx.ws, &e.id));
    changed();
    std::thread::spawn(move || {
        let ok = join_steps(&ctx, e, address.as_deref(), &changed);
        if !ok {
            changed();
            return;
        }
        watch_game(&ctx, e, &changed);
    });
    Ok(())
}

fn join_steps(ctx: &Context, e: &'static Entry, address: Option<&str>, changed: &Changed) -> bool {
    // Internet: the last setup run when it is fresh, else now.
    let fresh = {
        let n = net().lock().unwrap();
        let recent = n.checked_at.is_some_and(|at| now().saturating_sub(at) < 60);
        n.internet.clone().filter(|_| recent)
    };
    let internet = fresh.unwrap_or_else(|| internet_now().0);
    if !step(changed, internet) {
        return false;
    }
    // Build.
    let Some(b) = ctx.build().filter(|b| runs_on(e, &b.runtime)).cloned() else {
        let name = &e.name;
        step(
            changed,
            check(
                CheckId::Build,
                State::Bad,
                msg!("{name} does not run on the chosen build: pick one it runs on."),
                Some(Fix::PickBuild),
            ),
        );
        return false;
    };
    {
        let name = &b.name;
        step(
            changed,
            check(
                CheckId::Build,
                State::Ok,
                msg!("{name} is installed."),
                None,
            ),
        );
    }
    if e.client.how == How::Listed || e.repo.is_none() {
        let name = &e.name;
        step(
            changed,
            check(
                CheckId::Client,
                State::Bad,
                msg!("The launcher can't install {name}: see its page for how to get it."),
                None,
            ),
        );
        return false;
    }
    // Client: the project's own launcher or installer, from its release.
    if installed_tag(e, &ctx.ws, &ctx.game).is_none() {
        step(
            changed,
            check(
                CheckId::Client,
                State::Running,
                msg_str!("Downloading the client…"),
                None,
            ),
        );
        if let Err(error) = install_now(e, &ctx.ws, &ctx.game) {
            step(
                changed,
                check(
                    CheckId::Client,
                    State::Bad,
                    error,
                    Some(Fix::Install {
                        project: e.id.clone(),
                    }),
                ),
            );
            return false;
        }
    }
    if let Err(error) = client_into_build(e, ctx, &b) {
        step(
            changed,
            check(
                CheckId::Client,
                State::Bad,
                error,
                Some(Fix::Install {
                    project: e.id.clone(),
                }),
            ),
        );
        return false;
    }
    let tag = installed_tag(e, &ctx.ws, &ctx.game).unwrap_or_default();
    let name = &e.name;
    step(
        changed,
        check(
            CheckId::Client,
            State::Ok,
            msg!("{name} {tag} is installed."),
            None,
        ),
    );
    // Client version against the server's, when the list gives it.
    let server = address.and_then(|a| listed(&e.id, a, &ctx.ask));
    step(changed, version_step(e, ctx, &b, server.as_ref(), false));
    // Clashes stop the join: the fix moves files only on the player's press.
    let c = join_clash_check(e, &b, &crate::brand::local_base());
    if c.state == State::Bad {
        step(changed, c);
        return false;
    }
    step(changed, c);
    // The server itself.
    if let Some(address) = address {
        let s = server_step(e, ctx, address, server.as_ref());
        if !step(changed, s) {
            return false;
        }
    } else {
        step(
            changed,
            check(
                CheckId::Server,
                State::Skipped,
                msg_str!("No server picked: the client opens."),
                None,
            ),
        );
    }
    // The name, and what the client lets the launcher turn off.
    let Some(plan) = privacy_steps(e, ctx, &b, address, changed) else {
        return false;
    };
    // Start.
    match start_client(e, ctx, &b, address, &plan) {
        Ok((child, hint)) => {
            set_hint(hint);
            if let Some(j) = joining().lock().unwrap().as_mut() {
                j.child = child;
                j.build_dir = Some(b.folder.clone());
                j.view.state = if j.child.is_some() {
                    JoinState::WaitingGame
                } else {
                    JoinState::Done
                };
            }
            changed();
            true
        }
        Err(error) => {
            note(
                changed,
                check(CheckId::Client, State::Bad, error, Some(failed_fix(e))),
            );
            false
        }
    }
}

/// What a join would do (`cli mp join --dry-run`): its checks, and the commands it would run.
/// Nothing is installed, put into the build or started.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct DryRun {
    pub project: String,
    pub address: Option<String>,
    pub build: Option<String>,
    pub steps: Vec<Check>,
    /// The client is not installed: a join downloads it first.
    pub install: bool,
    /// The commands a join runs, in order: the program, then its arguments.
    pub commands: Vec<Vec<String>>,
    pub hint: Option<String>,
    /// The name it joins as (a new random one when none is saved).
    pub name: Option<String>,
    /// The privacy lines it would say: the name, each switch turned off, each one allowed.
    pub privacy: Vec<String>,
    /// Variables it sets on the client (`NAME=value`).
    pub env: Vec<String>,
    /// Keys it writes in the client's own config files (`<file>: key = value`).
    pub files: Vec<String>,
    /// No check said no.
    pub ok: bool,
}

fn normal_address(address: Option<String>) -> Result<Option<String>, String> {
    match address {
        Some(a) => split_address(&a)
            .map(|(h, p)| Some(format!("{h}:{p}")))
            .ok_or_else(|| String::from(msg_str!("That server address is not valid."))),
        None => Ok(None),
    }
}

/// The Join sheet's checks for `project` without its changes, and what it would run.
pub(crate) fn join_dry_run(
    ctx: &Context,
    project: &str,
    address: Option<String>,
) -> Result<DryRun, String> {
    let e = entry(project)?;
    let address = normal_address(address)?;
    Ok(dry_run_steps(ctx, e, address, Some(internet_now().0)))
}

/// `internet`: the internet check's answer; none (the tests) asks nothing on the network,
/// neither the lists nor the server.
fn dry_run_steps(
    ctx: &Context,
    e: &Entry,
    address: Option<String>,
    internet: Option<Check>,
) -> DryRun {
    let net = internet.is_some();
    let mut steps: Vec<Check> = internet.into_iter().collect();
    let name = &e.name;
    let b = ctx.build().filter(|b| runs_on(e, &b.runtime)).cloned();
    let mut install = false;
    let mut commands = Vec::new();
    let mut hint = None;
    let (mut join_name, mut privacy, mut env, mut files) =
        (None, Vec::new(), Vec::new(), Vec::new());
    match &b {
        None => steps.push(check(
            CheckId::Build,
            State::Bad,
            msg!("{name} does not run on the chosen build: pick one it runs on."),
            Some(Fix::PickBuild),
        )),
        Some(b) => {
            let name = &b.name;
            steps.push(check(
                CheckId::Build,
                State::Ok,
                msg!("{name} is installed."),
                None,
            ));
        }
    }
    if let Some(b) = &b {
        if e.client.how == How::Listed || e.repo.is_none() {
            steps.push(check(
                CheckId::Client,
                State::Bad,
                msg!("The launcher can't install {name}: see its page for how to get it."),
                None,
            ));
        } else {
            let tag = installed_tag(e, &ctx.ws, &ctx.game);
            install = tag.is_none();
            let server = match (&address, net) {
                (Some(a), true) => listed(&e.id, a, &ctx.ask),
                _ => None,
            };
            match &tag {
                Some(tag) => {
                    steps.push(check(
                        CheckId::Client,
                        State::Ok,
                        msg!("{name} {tag} is installed."),
                        None,
                    ));
                    steps.push(version_step(e, ctx, b, server.as_ref(), true));
                }
                None => steps.push(check(
                    CheckId::Client,
                    State::Warn,
                    msg_str!("Install the client first."),
                    Some(Fix::Install {
                        project: e.id.clone(),
                    }),
                )),
            }
            steps.push(join_clash_check(e, b, &crate::brand::local_base()));
            match &address {
                Some(a) if net => steps.push(server_step(e, ctx, a, server.as_ref())),
                Some(_) => {}
                None => steps.push(check(
                    CheckId::Server,
                    State::Skipped,
                    msg_str!("No server picked: the client opens."),
                    None,
                )),
            }
            let line = |program: &Path, args: &[std::ffi::OsString]| {
                std::iter::once(program.display().to_string())
                    .chain(args.iter().map(|a| a.to_string_lossy().into_owned()))
                    .collect::<Vec<_>>()
            };
            let dir = client_dir(&ctx.ws, &e.id);
            let (name, random, plan) = privacy_plan(e, ctx, b, address.as_deref());
            privacy.push(privacy::name_line(&name, random));
            privacy.extend(plan.off.iter().map(|w| privacy::off_line(*w)));
            privacy.extend(plan.allowed.iter().map(|w| privacy::allowed_line(*w)));
            env = plan.env.iter().map(|(k, v)| format!("{k}={v}")).collect();
            files = plan
                .files
                .iter()
                .map(|f| {
                    let key = f.key.as_deref().unwrap_or("(whole file)");
                    format!("{}: {key} = {}", f.path.display(), f.value)
                })
                .collect();
            join_name = Some(name);
            if let Some(tool_name) = tool_name(e) {
                let program = tool(e, &ctx.ws).unwrap_or_else(|| dir.join(tool_name));
                commands.push(line(&program, &into_build_args(e, b)));
                for (_, args) in &plan.commands {
                    commands.push(line(&program, args));
                }
                let (mut args, h) = start_args(e, b, &ctx.game, address.as_deref());
                if !args.is_empty() {
                    args.extend(plan.flags.iter().cloned());
                }
                let program = start_program(e, b, program, address.as_deref());
                commands.push(line(&program, &args));
                hint = h;
            } else if let Some(program) = e.client.program.as_deref() {
                if e.client.how == How::Overlay {
                    commands.push(line(&b.folder.join(program), &[]));
                } else {
                    let path = client_program(e, &ctx.ws).unwrap_or_else(|| dir.join(program));
                    commands.push(line(&path, &[]));
                    hint = guided_hint(e, address.as_deref());
                }
            }
        }
    }
    let ok = steps.iter().all(|c| c.state != State::Bad);
    DryRun {
        project: e.id.clone(),
        address,
        build: b.map(|b| b.repo),
        steps,
        install,
        commands,
        hint,
        name: join_name,
        privacy,
        env,
        files,
        ok,
    }
}

/// Waits for the started client and reads what its log says.
fn watch_game(ctx: &Context, e: &Entry, changed: &Changed) {
    // Whether the client ended with an error (a non-zero exit code).
    let mut failed_exit = false;
    let mut ticks = 0u32;
    loop {
        let ended = {
            let mut j = joining().lock().unwrap();
            match j.as_mut() {
                None => return,
                Some(j) => match j.child.as_mut() {
                    None => true,
                    Some(c) => match c.try_wait() {
                        Ok(None) => false,
                        Ok(Some(status)) => {
                            failed_exit = !status.success();
                            true
                        }
                        Err(_) => true,
                    },
                },
            }
        };
        if ended {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
        ticks += 1;
        if ticks % 10 == 0 {
            note_quarantine(ctx, e, changed);
        }
    }
    // The client ended well, but the game it started may still run (AmericasM's launcher exits
    // once the game is up): wait for that too, else the join reads its log too early.
    if !failed_exit {
        let build_dir = joining()
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|j| j.build_dir.clone());
        let folders: Vec<PathBuf> = build_dir
            .into_iter()
            .chain(game_folder(&ctx.game))
            .collect();
        while joining()
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|j| j.view.state == JoinState::WaitingGame)
            && folders
                .iter()
                .any(|d| crate::platform::programs_running_under(d))
        {
            std::thread::sleep(Duration::from_secs(3));
            ticks += 1;
            if ticks % 7 == 0 {
                note_quarantine(ctx, e, changed);
            }
        }
    }
    let private = crate::report::private_text(&ctx.ws, [ctx.game.display().to_string()]);
    let mut problem = problem_after(e, ctx, &private);
    // Windows Security's find explains a stuck or closed game better than any log line.
    if note_quarantine(ctx, e, changed) {
        problem = joining()
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|j| j.view.problem.clone());
    }
    if failed_exit
        && problem.as_ref().is_none_or(|p| p.code == "unknown")
        && problem.as_ref().is_none_or(|p| p.code == "unknown")
    {
        // An error no rule knows: say so with the client's last line rather than "done".
        let line =
            last_line(&join_log(&ctx.ws, &e.id)).map(|line| crate::report::scrub(&line, &private));
        problem = Some(Problem {
            code: "client-crashed".into(),
            line: line.or_else(|| problem.and_then(|p| p.line)),
            log_index: None,
        });
    }
    if let Some(j) = joining().lock().unwrap().as_mut() {
        if j.view.state == JoinState::WaitingGame {
            j.view.state = if problem.as_ref().is_some_and(|p| p.code != "unknown") {
                JoinState::Failed
            } else {
                JoinState::Done
            };
        }
        if j.view.state == JoinState::Failed && j.privacy_applied {
            let name = &e.name;
            j.view.steps.push(check(
                CheckId::Client,
                State::Warn,
                msg!(
                    "If {name} needs something the launcher turned off, review its privacy items."
                ),
                Some(Fix::ReviewPrivacy {
                    project: e.id.clone(),
                }),
            ));
        }
        j.view.problem = problem;
        j.child = None;
        if let Some((folder, name)) = j.random_vimp.take() {
            forget_random_vimp(&ctx.ws, &e.id, &folder, &name, &private);
        }
    }
    changed();
}

/// After a VI-MP session under a random name (read for problems already): VI-MP keeps a game
/// data folder per name (`<build>\vimp\<name>`, a copy of the build's data, ~3 MB) and per-name
/// files, none used again since the next join has a new name. Keeps the session's two logs as
/// one rolling copy each in the launcher's logs (scrubbed), then removes those per-name files.
/// Only names of the launcher's own `Player-NNNN` form, never one the player picked.
fn forget_random_vimp(ws: &Path, id: &str, folder: &Path, name: &str, private: &[String]) {
    if !privacy::is_random_name(name) {
        return;
    }
    let logs = ws.join("logs");
    let keep = [
        (folder.join(format!("vimp-play-{name}.log")), "game"),
        (
            folder.join("mods").join(format!("vimp-{name}.log")),
            "client",
        ),
    ];
    for (from, kind) in &keep {
        let lines = tail(from, 5000);
        if lines.is_empty() {
            continue;
        }
        let text: Vec<String> = lines
            .iter()
            .map(|line| crate::report::scrub(line, private))
            .collect();
        let _ = std::fs::create_dir_all(&logs);
        let _ = std::fs::write(
            logs.join(format!("mp-{id}-{kind}.log")),
            text.join("\n") + "\n",
        );
    }
    for (from, _) in &keep {
        let _ = std::fs::remove_file(from);
    }
    let _ = std::fs::remove_file(folder.join("mods").join(format!("vimp-{name}-sesion.txt")));
    let data = folder.join("vimp").join(name);
    // Only a folder VI-MP made under `<build>\vimp`, by that exact name.
    if data.parent() == Some(folder.join("vimp").as_path()) && data.is_dir() {
        let _ = std::fs::remove_dir_all(&data);
    }
}

/// The last line with text in a log, if any.
fn last_line(file: &Path) -> Option<String> {
    tail(file, 50)
        .into_iter()
        .rev()
        .find(|line| !line.trim().is_empty())
}

// --- Fixes ----------------------------------------------------------------------------------

pub(crate) fn fix(ctx: Context, f: &Fix, changed: Changed) -> Result<(), String> {
    let build_of = |repo: &str| {
        ctx.builds
            .iter()
            .find(|b| b.repo.eq_ignore_ascii_case(repo))
            .cloned()
            .ok_or_else(|| String::from(msg_str!("That build is not installed.")))
    };
    match f {
        Fix::Retry => {
            check_start(&ctx, true, changed);
            Ok(())
        }
        Fix::PickBuild | Fix::ReviewPrivacy { .. } => Ok(()),
        Fix::NetworkSettings => {
            if cfg!(windows) {
                crate::platform::open_url("ms-settings:network-status")
            } else {
                Ok(())
            }
        }
        Fix::Install { project } | Fix::Update { project, .. } => {
            install(project, ctx.ws.clone(), ctx.game.clone(), changed)
        }
        Fix::SetAside { project, repo } => {
            let e = entry(project)?;
            set_aside(e, &build_of(repo)?, &crate::brand::local_base()).map(|_| ())
        }
        Fix::PutBack { project, repo } => {
            let e = entry(project)?;
            put_back(e, &build_of(repo)?, &crate::brand::local_base()).map(|_| ())
        }
        Fix::Firewall { project } => add_firewall_rule(entry(project)?, &ctx.ws),
    }
}

fn add_firewall_rule(e: &Entry, ws: &Path) -> Result<(), String> {
    if !cfg!(windows) {
        return Ok(());
    }
    if server_here(e).is_none() {
        return Err(msg_str!("This project has no server for this system.").into());
    }
    let program = server_program(e, ws)
        .ok_or_else(|| String::from(msg_str!("Download the server first.")))?;
    // One prompt: every inbound allow rule for this program (Windows' own prompt makes them
    // for public networks too) is narrowed to home networks, and the launcher's rule is added,
    // for home networks only, when there is none.
    let program = ps_quote(&program.display().to_string());
    let rule = ps_quote(&rule_name(e));
    let script = format!(
        "Get-NetFirewallApplicationFilter -Program {program} -ErrorAction SilentlyContinue \
         | Get-NetFirewallRule | Where-Object {{ $_.Direction -eq 'Inbound' -and $_.Action -eq \
         'Allow' }} | Set-NetFirewallRule -Profile Private; \
         if (-not (Get-NetFirewallRule -DisplayName {rule} -ErrorAction SilentlyContinue)) {{ \
         New-NetFirewallRule -DisplayName {rule} -Direction Inbound -Action Allow -Program \
         {program} -Profile Private | Out-Null }}"
    );
    let mut c = Command::new("powershell");
    c.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]);
    match crate::platform::run_elevated(&c, |_| {})? {
        Some(status) if status.success() => Ok(()),
        Some(_) => Err(msg_str!("Windows did not add the firewall rule.").into()),
        None => Err(msg_str!(
            "The firewall rule was not added: Windows asked, and the answer was no."
        )
        .into()),
    }
}

// --- Details for a report -------------------------------------------------------------------

pub(crate) fn details(ctx: &Context) -> String {
    let private = crate::report::private_text(&ctx.ws, [ctx.game.display().to_string()]);
    let mut out = vec![
        format!("VILauncher {}", env!("CARGO_PKG_VERSION")),
        format!(
            "System: {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    ];
    match ctx.build() {
        Some(b) => out.push(format!("Build: {} ({})", b.name, b.runtime)),
        None => out.push("Build: none picked".into()),
    }
    let line = |c: &Check| format!("  {:?} {:?}: {}", c.id, c.state, c.line);
    out.push("Checks:".into());
    out.extend(setup_view(ctx).checks.iter().map(line));
    if let Some(j) = join_view() {
        let e = entry(&j.project).ok();
        let version = e.and_then(|e| installed_tag(e, &ctx.ws, &ctx.game));
        out.push(format!(
            "Join: {} client {} state {:?}",
            j.project,
            version.as_deref().unwrap_or("not installed"),
            j.state
        ));
        if let Some(address) = &j.address {
            let server = listed(&j.project, address, &ctx.ask);
            out.push(format!(
                "Server version: {}",
                server
                    .and_then(|s| s.version)
                    .as_deref()
                    .unwrap_or("unknown")
            ));
        }
        out.extend(j.steps.iter().map(line));
        if let Some(p) = &j.problem {
            out.push(format!(
                "Problem: {} {}",
                p.code,
                p.line.as_deref().unwrap_or("")
            ));
        }
        let log = tail(&join_log(&ctx.ws, &j.project), 40);
        if !log.is_empty() {
            out.push("Log (last 40 lines):".into());
            out.extend(log);
        }
    }
    let text = out.join("\n");
    // Addresses of servers stay; public addresses of this PC never reach here (masked). In
    // streamer mode, every address and folder is hidden.
    let text = crate::report::scrub(&text, &private);
    if ctx.streamer {
        privacy::mask(&text)
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplayer_stun_messages_round_trip() {
        let id = [7u8; 12];
        let req = stun_request(&id);
        assert_eq!(&req[0..4], &[0, 1, 0, 0]);
        assert_eq!(&req[4..8], &MAGIC.to_be_bytes());
        // A canned Binding success with XOR-MAPPED-ADDRESS 203.0.113.7:54321.
        let (ip, port) = ([203u8, 0, 113, 7], 54321u16);
        let xport = port ^ (MAGIC >> 16) as u16;
        let xip = u32::from_be_bytes(ip) ^ MAGIC;
        let mut m = vec![0x01, 0x01, 0x00, 12];
        m.extend(MAGIC.to_be_bytes());
        m.extend(id);
        m.extend([0x00, 0x20, 0x00, 0x08, 0x00, 0x01]);
        m.extend(xport.to_be_bytes());
        m.extend(xip.to_be_bytes());
        assert_eq!(stun_response(&m, &id), Some(SocketAddr::from((ip, port))));
        assert_eq!(stun_response(&m, &[8u8; 12]), None);
        assert_eq!(stun_response(&m[..10], &id), None);
        let a = SocketAddr::from((ip, port));
        let keeps = reachable_check(Some(a), Some(a), Some(30120));
        assert_eq!(keeps.state, State::Ok);
        assert!(keeps.line.contains("203.0.x.x") && !keeps.line.contains("113.7"));
        let b = SocketAddr::from((ip, port + 1));
        assert_eq!(
            reachable_check(Some(a), Some(b), Some(30120)).state,
            State::Warn
        );
        assert_eq!(reachable_check(None, None, None).state, State::Bad);
    }

    #[test]
    fn multiplayer_internet_is_classified() {
        let fast = Https::Answered {
            took: Duration::from_millis(300),
            remaining: Some(42),
            reset: None,
        };
        let (i, g) = classify(true, true, &fast);
        assert_eq!((i.state, g.state), (State::Ok, State::Ok));
        assert_eq!(
            classify(false, false, &Https::Failed).0.fix,
            Some(Fix::NetworkSettings)
        );
        assert!(classify(false, true, &Https::Failed).0.line.contains("DNS"));
        assert!(classify(true, true, &Https::Failed)
            .0
            .line
            .contains("blocked"));
        let slow = Https::Answered {
            took: Duration::from_secs(5),
            remaining: Some(0),
            reset: Some(1_800_000_000),
        };
        let (i, g) = classify(true, true, &slow);
        assert_eq!((i.state, g.state), (State::Warn, State::Warn));
        let lists = [
            ListState {
                project: "a.b".into(),
                name: "A".into(),
                ok: true,
                count: 1,
                error: None,
            },
            ListState {
                project: "c.d".into(),
                name: "C".into(),
                ok: false,
                count: 0,
                error: Some("x".into()),
            },
        ];
        assert_eq!(lists_check(&lists).state, State::Warn);
        assert_eq!(lists_check(&lists[1..]).state, State::Bad);
        assert_eq!(lists_check(&lists[..1]).state, State::Ok);
    }

    #[test]
    fn multiplayer_set_aside_and_put_back_round_trip() {
        let t = std::env::temp_dir().join(format!("vilauncher-mp-aside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let mods = t.join("vodka").join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        for f in ["sixm.dll", "sixm_host.dll", "vimp.asi", "other.asi"] {
            std::fs::write(mods.join(f), f).unwrap();
        }
        let b = Build {
            key: "a/vodka".into(),
            repo: "a/vodka".into(),
            name: "VODKA".into(),
            runtime: "vodka".into(),
            folder: t.join("vodka"),
            exe: PathBuf::new(),
        };
        let local = t.join("local");
        assert_eq!(clash_check(&b, &local).state, State::Bad);
        let fastermp = entry("traidy2222.fastermp").unwrap();
        assert_eq!(set_aside(fastermp, &b, &local).unwrap(), 2);
        // Joining FasterMP now: VI-MP, still there, is named and its set-aside is the fix.
        let c = join_clash_check(fastermp, &b, &local);
        assert_eq!(c.state, State::Bad);
        assert!(
            matches!(c.fix, Some(Fix::SetAside { ref project, .. }) if project == "vi-mp.vi-mp")
        );
        // Joining VI-MP is fine: it is the only client there.
        let vimp = entry("vi-mp.vi-mp").unwrap();
        assert_eq!(join_clash_check(vimp, &b, &local).state, State::Ok);
        assert!(
            !mods.join("sixm.dll").exists()
                && mods.join("vimp.asi").is_file()
                && mods.join("other.asi").is_file()
        );
        assert!(mods
            .join(OFF)
            .join(&fastermp.id)
            .join("sixm_host.dll")
            .is_file());
        let c = clash_check(&b, &local);
        assert_eq!(c.state, State::Ok);
        assert!(matches!(c.fix, Some(Fix::PutBack { .. })));
        // A file back in the folder meanwhile is never overwritten.
        std::fs::write(mods.join("sixm.dll"), b"new").unwrap();
        assert!(put_back(fastermp, &b, &local).is_err());
        assert_eq!(std::fs::read(mods.join("sixm.dll")).unwrap(), b"new");
        assert!(mods.join("sixm_host.dll").is_file());
        std::fs::remove_file(mods.join("sixm.dll")).unwrap();
        assert_eq!(put_back(fastermp, &b, &local).unwrap(), 1);
        assert_eq!(std::fs::read(mods.join("sixm.dll")).unwrap(), b"sixm.dll");
        assert!(!mods.join(OFF).join(&fastermp.id).exists());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn multiplayer_problem_patterns_match_their_source_lines() {
        let all = problems();
        assert!(!all.is_empty());
        const CODES: &[&str] = &[
            "version-mismatch",
            "server-full",
            "timed-out",
            "refused",
            "banned",
            "wrong-password",
            "needs-account",
            "game-version",
            "client-crashed",
        ];
        for (project, patterns) in all {
            assert!(entry(project).is_ok(), "{project}");
            for p in patterns {
                assert!(CODES.contains(&p.code.as_str()), "{project}: {}", p.code);
                let re = regex::Regex::new(&p.regex).unwrap();
                assert!(
                    !p.test.is_empty() && re.is_match(&p.test),
                    "{project}: {} vs {}",
                    p.regex,
                    p.test
                );
                let lines = vec!["starting".to_owned(), p.test.clone(), "bye".to_owned()];
                let found = find_problem(project, &lines).unwrap();
                assert_eq!(found.1, p.test);
            }
        }
        let unknown = find_problem(
            "vi-mp.vi-mp",
            &["ok".into(), "ERROR something odd".into(), "done".into()],
        );
        assert_eq!(
            unknown,
            Some(("unknown".into(), "ERROR something odd".into()))
        );
        assert_eq!(find_problem("vi-mp.vi-mp", &["all good".into()]), None);
    }

    #[test]
    fn multiplayer_ports_are_tested_by_binding() {
        let taken = UdpSocket::bind("0.0.0.0:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        assert!(!port_free(port, "udp"));
        drop(taken);
        let fix = serde_json::to_value(Fix::SetAside {
            project: "a.b".into(),
            repo: "x/y".into(),
        })
        .unwrap();
        assert_eq!(
            fix,
            json!({"kind": "set-aside", "project": "a.b", "repo": "x/y"})
        );
        let back: Fix = serde_json::from_value(json!({"kind": "network-settings"})).unwrap();
        assert_eq!(back, Fix::NetworkSettings);
    }
}

// --- Per project: into the build, versions, the server, the start --------------------------

/// The client's own program in its folder.
fn client_program(e: &Entry, ws: &Path) -> Option<PathBuf> {
    find_file(&client_dir(ws, &e.id), e.client.program.as_deref()?)
}

/// Runs a client's own command, its output added to the join log; its exit code.
fn run_logged(
    program: &Path,
    args: &[std::ffi::OsString],
    ws: &Path,
    id: &str,
) -> Result<i32, String> {
    let log = join_log(ws, id);
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut c = Command::new(program);
    c.args(args)
        .current_dir(program.parent().unwrap_or(ws))
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    crate::hide_window(&mut c);
    let status = c.status().map_err(|error| {
        let program = program.file_name().unwrap_or_default().to_string_lossy();
        msg!("Could not start {program}: {error}")
    })?;
    Ok(status.code().unwrap_or(-1))
}

fn os(text: impl AsRef<std::ffi::OsStr>) -> std::ffi::OsString {
    text.as_ref().to_os_string()
}

/// The project's command-line program in its client folder (checked in each project's source,
/// 2026-12-19): VI-MP's `vimp.exe`, FasterMP's `sixm-launcher.exe` (what `launcher.bat` runs),
/// AmericasM's `AmericasM-Setup.exe` (one program for setup, update and start).
fn tool(e: &Entry, ws: &Path) -> Option<PathBuf> {
    find_file(&client_dir(ws, &e.id), tool_name(e)?)
}

fn tool_name(e: &Entry) -> Option<&'static str> {
    Some(match e.id.as_str() {
        "vi-mp.vi-mp" => "vimp.exe",
        "traidy2222.fastermp" => "sixm-launcher.exe",
        "vonsek.americasm" => "AmericasM-Setup.exe",
        _ => return None,
    })
}

/// The arguments of the project's command that puts its client into the build.
fn into_build_args(e: &Entry, b: &Build) -> Vec<std::ffi::OsString> {
    match e.id.as_str() {
        "vi-mp.vi-mp" => vec![os("install"), os("--larp"), os(&b.folder)],
        "traidy2222.fastermp" => vec![os("--runner"), os(&b.exe), os("--install-only")],
        _ => vec![os("--target"), os(&b.folder), os("--update")],
    }
}

/// Puts the client into the build with the project's own command, where it has one:
/// `vimp install --larp <build>`, `sixm-launcher --runner <exe> --install-only`,
/// `AmericasM-Setup --target <build> --update`. The others' launchers do it themselves.
fn client_into_build(e: &Entry, ctx: &Context, b: &Build) -> Result<(), String> {
    let Some(program) = tool(e, &ctx.ws) else {
        return Ok(());
    };
    if !cfg!(windows) {
        return Err(msg_str!("This project's client runs on Windows only.").into());
    }
    let code = run_logged(&program, &into_build_args(e, b), &ctx.ws, &e.id)?;
    if code != 0 {
        let name = &e.name;
        let build = &b.name;
        return Err(msg!("{name} could not put its client into {build} (exit code {code}). Its output is in the join log."));
    }
    Ok(())
}

/// The client's version against the server's, where the list gives a comparable one. `dry`:
/// only look (VI-MP is not switched to the server's version).
fn version_step(
    e: &Entry,
    ctx: &Context,
    _b: &Build,
    server: Option<&ServerEntry>,
    dry: bool,
) -> Check {
    let name = &e.name;
    let mine = installed_tag(e, &ctx.ws, &ctx.game).unwrap_or_default();
    let theirs = server.and_then(|s| s.version.clone());
    let comparable = matches!(e.id.as_str(), "vi-mp.vi-mp" | "tideopl.gottwoapples");
    if let (true, Some(v)) = (comparable, theirs) {
        if semver_of(&mine) == semver_of(&v) {
            return check(
                CheckId::ClientVersion,
                State::Ok,
                msg!("Your {name} matches the server ({v})."),
                None,
            );
        }
        // VI-MP can switch to the server's version itself.
        if let (Some(program), "vi-mp.vi-mp", true, false) =
            (tool(e, &ctx.ws), e.id.as_str(), cfg!(windows), dry)
        {
            let args = [os("update"), os("--to"), os(&v)];
            if run_logged(&program, &args, &ctx.ws, &e.id).is_ok_and(|code| code == 0) {
                return check(
                    CheckId::ClientVersion,
                    State::Ok,
                    msg!("{name} was switched to {v} for this server."),
                    None,
                );
            }
        }
        return check(
            CheckId::ClientVersion,
            State::Warn,
            msg!("The server runs {name} {v}, yours is {mine}: you may not get in."),
            Some(Fix::Update {
                project: e.id.clone(),
                to: Some(v),
            }),
        );
    }
    let latest = e.repo.as_deref().and_then(|r| latest_kept(r).0);
    match latest {
        Some(l) if !mine.is_empty() && l != mine => check(
            CheckId::ClientVersion,
            State::Warn,
            msg!("A newer {name} is out ({l}); yours is {mine}."),
            Some(Fix::Update {
                project: e.id.clone(),
                to: Some(l),
            }),
        ),
        _ => check(
            CheckId::ClientVersion,
            State::Ok,
            msg!("{name} {mine} is the newest the launcher knows."),
            None,
        ),
    }
}

/// What `vimp info <addr> --json` prints (cli/src/main.rs): online, players, max, ping_ms,
/// compatible.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct VimpInfo {
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub players: u32,
    #[serde(default)]
    pub max: u32,
    #[serde(default)]
    pub ping_ms: u64,
    #[serde(default = "yes")]
    pub compatible: bool,
}

fn yes() -> bool {
    true
}

pub(crate) fn vimp_info_check(name: &str, info: Option<VimpInfo>) -> Check {
    let Some(i) = info.filter(|i| i.online) else {
        return check(
            CheckId::Server,
            State::Bad,
            msg_str!("The server does not answer: it may be off."),
            Some(Fix::Retry),
        );
    };
    let (players, max, ping) = (i.players, i.max, i.ping_ms);
    if !i.compatible {
        return check(
            CheckId::Server,
            State::Bad,
            msg!("The server speaks another {name} version: update to the same one."),
            Some(Fix::Retry),
        );
    }
    if max > 0 && players >= max {
        return check(
            CheckId::Server,
            State::Warn,
            msg!("The server is full ({players}/{max})."),
            Some(Fix::Retry),
        );
    }
    check(
        CheckId::Server,
        State::Ok,
        msg!("The server answers: {players}/{max} players, {ping} ms."),
        None,
    )
}

/// Is the server there: VI-MP asks it (`vimp info`), AmericasM's status page on its port; the
/// others by their list entry and DNS. No packet of ours goes to another game port.
fn server_step(e: &Entry, ctx: &Context, address: &str, server: Option<&ServerEntry>) -> Check {
    let name = &e.name;
    if let (Some(program), "vi-mp.vi-mp", true) = (tool(e, &ctx.ws), e.id.as_str(), cfg!(windows)) {
        let mut c = Command::new(&program);
        c.args(["info", address, "--json"]).stdin(Stdio::null());
        crate::hide_window(&mut c);
        let info = c
            .output()
            .ok()
            .and_then(|o| serde_json::from_slice::<VimpInfo>(&o.stdout).ok());
        return vimp_info_check(name, info);
    }
    if e.id == "vonsek.americasm" {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(3))
            .redirects(0)
            .user_agent(crate::brand::USER_AGENT)
            .build();
        return match agent.get(&format!("http://{address}/")).call() {
            Ok(_) | Err(ureq::Error::Status(..)) => {
                check(CheckId::Server, State::Ok, msg_str!("The server answers."), None)
            }
            Err(_) => check(
                CheckId::Server,
                State::Warn,
                msg_str!("The server's status page did not answer: it may be off, or only let players in."),
                Some(Fix::Retry),
            ),
        };
    }
    let host = split_address(address).map(|(h, _)| h).unwrap_or_default();
    let host = host.trim_matches(['[', ']']);
    if host.parse::<std::net::IpAddr>().is_err() && !resolves(host) {
        return check(
            CheckId::Server,
            State::Bad,
            msg!("The server's name {host} can't be looked up."),
            Some(Fix::Retry),
        );
    }
    let nearby = match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(std::net::IpAddr::V6(ip)) => ip.is_loopback(),
        Err(_) => host.eq_ignore_ascii_case("localhost"),
    };
    if server.is_none() && nearby {
        return check(
            CheckId::Server,
            State::Ok,
            msg_str!("A server on this PC or your home network: public lists don't show it."),
            None,
        );
    }
    match server {
        Some(_) => check(
            CheckId::Server,
            State::Ok,
            msg_str!("The server is in its list right now."),
            None,
        ),
        None => check(
            CheckId::Server,
            State::Warn,
            msg_str!("The server is not in its list right now: it may be off."),
            Some(Fix::Retry),
        ),
    }
}

/// Starts a child with its output in the join log.
fn spawn_logged(
    program: &Path,
    args: &[std::ffi::OsString],
    ws: &Path,
    id: &str,
    env: &[(String, String)],
) -> Result<Child, String> {
    let log = join_log(ws, id);
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut c = Command::new(program);
    c.args(args)
        .current_dir(program.parent().unwrap_or(ws))
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .envs(env.iter().map(|(k, v)| (k, v)));
    // From the command line: the game keeps running when the terminal closes or gets Ctrl-C.
    crate::platform::outlive_console(&mut c);
    c.spawn().map_err(|error| {
        let program = program.file_name().unwrap_or_default().to_string_lossy();
        msg!("Could not start {program}: {error}")
    })
}

/// Starts the client as far as the project lets the launcher go, and what the player does next.
fn start_client(
    e: &Entry,
    ctx: &Context,
    b: &Build,
    address: Option<&str>,
    plan: &privacy::Plan,
) -> Result<(Option<Child>, Option<String>), String> {
    if !cfg!(windows) {
        return Err(msg_str!("This project's client runs on Windows only.").into());
    }
    if e.client.how == How::Overlay {
        open_overlay(e, &ctx.ws, b)?;
        return Ok((None, None));
    }
    if let Some(program) = tool(e, &ctx.ws) {
        let program = start_program(e, b, program, address);
        let (mut args, hint) = start_args(e, b, &ctx.game, address);
        if !args.is_empty() {
            args.extend(plan.flags.iter().cloned());
        }
        let child = spawn_logged(&program, &args, &ctx.ws, &e.id, &plan.env)?;
        return Ok((Some(child), hint));
    }
    // Guided: the project's own launcher opens, the player picks the server there.
    let program = client_program(e, &ctx.ws)
        .ok_or_else(|| String::from(msg_str!("Install the client first.")))?;
    let child = spawn_logged(&program, &[], &ctx.ws, &e.id, &plan.env)?;
    Ok((Some(child), guided_hint(e, address)))
}

fn guided_hint(e: &Entry, address: Option<&str>) -> Option<String> {
    let name = &e.name;
    Some(match address {
        Some(address) => {
            msg!("{name}'s own launcher is open: join {address} there (it is copied).")
        }
        None => msg!("{name}'s own launcher is open: pick a server there."),
    })
}

/// The game's program in the game folder (the one VI-MP's `--game` takes).
const GAME_EXE: &str = "game_scarlett_master.exe";

/// The program a join starts: the project's tool, except AmericasM, whose `--update --target`
/// installs `AmericasM.exe` beside the build's program; its `americasm://` handler is that copy
/// (`"<build>\AmericasM.exe" --connect-uri "%1"`), which knows the build it sits in.
fn start_program(e: &Entry, b: &Build, tool: PathBuf, address: Option<&str>) -> PathBuf {
    if e.id == "vonsek.americasm" && address.is_some() {
        return b.folder.join("AmericasM.exe");
    }
    tool
}

/// The arguments the project's own program starts the game with, and what the player does next.
fn start_args(
    e: &Entry,
    b: &Build,
    game: &Path,
    address: Option<&str>,
) -> (Vec<std::ffi::OsString>, Option<String>) {
    let link = address.and_then(|a| e.join.and_then(|k| join_link(k, a)));
    match (e.id.as_str(), address) {
        ("vi-mp.vi-mp", Some(a)) => {
            // --wait: vimp stays until the game ends (without it, it starts the game and leaves
            // at once), so the launcher sees the end of the session and reads the logs then.
            let mut args = vec![os("play"), os(a), os("--larp"), os(&b.folder), os("--wait")];
            // vimp looks for the game beside the build or in its own config only, and stops
            // with "game_scarlett_master.exe not found" otherwise: pass the launcher's game.
            let exe = game.join(GAME_EXE);
            if !game.as_os_str().is_empty() && exe.is_file() {
                args.extend([os("--game"), os(&exe)]);
            }
            (args, None)
        }
        // Exactly one argument: AmericasM refuses a protocol launch with any other flag, and
        // finds the build from the copy it installed there (`start_program`).
        ("vonsek.americasm", Some(_)) => (
            vec![os("--connect-uri"), os(link.unwrap_or_default())],
            None,
        ),
        ("vonsek.americasm", None) => (vec![os("--target"), os(&b.folder)], None),
        ("traidy2222.fastermp", Some(_)) => (
            vec![os("--runner"), os(&b.exe)],
            Some(
                msg_str!("In the game, press F8 and paste the server's address (it is copied).")
                    .to_owned(),
            ),
        ),
        ("traidy2222.fastermp", None) => (vec![os("--runner"), os(&b.exe)], None),
        // VI-MP without a server: its own window.
        _ => (Vec::new(), None),
    }
}

#[cfg(test)]
mod join_tests {
    use super::*;

    #[test]
    fn multiplayer_windows_security_finds_are_read() {
        let folders = [
            PathBuf::from("D:/Games/vodka"),
            PathBuf::from("D:/VIL/multiplayer/a.b"),
        ];
        // One find, as PowerShell writes a single object.
        let one = r#"{"name":"Trojan:Win32/Bearfoos.A!ml","files":["file:_D:\\Games\\vodka\\mods\\americasm.asi"]}"#;
        assert_eq!(
            quarantined_from_json(one, &folders),
            Some((
                "Trojan:Win32/Bearfoos.A!ml".into(),
                PathBuf::from("D:\\Games\\vodka\\mods\\americasm.asi")
            ))
        );
        // A find elsewhere, or in a folder that only starts the same, is not this join's.
        let other = r#"[{"name":"X","files":["file:_C:\\Temp\\x.dll"]},{"name":"Y","files":"file:_D:\\Games\\vodka2\\y.dll"}]"#;
        assert_eq!(quarantined_from_json(other, &folders), None);
        assert_eq!(quarantined_from_json("", &folders), None);
    }

    #[test]
    fn multiplayer_empty_failure_lists_are_not_errors() {
        // AmericasM's ready line, seen after a good join on VODKA.
        let ok = "[v3.7.1 proto=2] [story_guard] hooked=69 of 69 ready=true missing=[] failed=[]";
        assert!(!looks_like_error(ok));
        assert!(!looks_like_error("errors=0 warnings=2"));
        assert!(!looks_like_error("error: none"));
        assert!(looks_like_error("failed=[ped_spawn]"));
        assert!(looks_like_error(
            "Error: invalid americasm:// protocol launch"
        ));
        assert!(looks_like_error("errors=0 then fatal: out of memory"));
        assert_eq!(find_problem("nobody.nothing", &[ok.to_owned()]), None);
    }

    #[test]
    fn multiplayer_americasm_joins_through_its_copy_in_the_build() {
        let b = Build {
            key: "skuza-oss/vodka".into(),
            repo: "skuza-oss/vodka".into(),
            name: "VODKA".into(),
            runtime: "vodka".into(),
            folder: PathBuf::from("D:/VODKA"),
            exe: PathBuf::from("D:/VODKA/vodka.exe"),
        };
        let e = entry("vonsek.americasm").unwrap();
        let (args, _) = start_args(e, &b, Path::new(""), Some("127.0.0.1:30120"));
        // Only the link: AmericasM refuses a protocol launch with other flags.
        assert_eq!(
            args,
            [
                os("--connect-uri"),
                os("americasm://connect/127.0.0.1:30120")
            ]
        );
        let setup = PathBuf::from("ws/AmericasM-Setup.exe");
        assert_eq!(
            start_program(e, &b, setup.clone(), Some("127.0.0.1:30120")),
            b.folder.join("AmericasM.exe")
        );
        assert_eq!(start_program(e, &b, setup.clone(), None), setup);
    }

    #[test]
    fn multiplayer_firewall_rules_are_read_and_judged() {
        // Windows' own prompt: a TCP and a UDP rule for public networks.
        let f =
            firewall_from_json(r#"{"profiles":["Public","Public"],"networks":"Private"}"#).unwrap();
        assert_eq!(
            f,
            Firewall {
                home: false,
                public: true,
                on_public_network: false
            }
        );
        let any = firewall_from_json(r#"{"profiles":"Any","networks":["Private"]}"#).unwrap();
        assert!(any.home && any.public);
        let home = firewall_from_json(r#"{"profiles":["Private, Domain"],"networks":["Public"]}"#)
            .unwrap();
        assert!(home.home && !home.public && home.on_public_network);
        let none = firewall_from_json(r#"{"profiles":[],"networks":[]}"#).unwrap();
        assert_eq!(none, Firewall::default());
        assert!(firewall_from_json("not json").is_none());
        let e = entry("vi-mp.vi-mp").unwrap();
        let state = |f| {
            let c = firewall_check(e, f);
            (c.state, c.fix)
        };
        let firewall = Some(Fix::Firewall {
            project: e.id.clone(),
        });
        assert_eq!(state(Some(f)), (State::Warn, firewall.clone()));
        assert_eq!(state(Some(none)), (State::Warn, firewall));
        assert_eq!(state(Some(home)), (State::Warn, Some(Fix::NetworkSettings)));
        let ok = Firewall {
            home: true,
            ..Default::default()
        };
        assert_eq!(state(Some(ok)), (State::Ok, None));
        assert_eq!(state(None), (State::Skipped, None));
        assert_eq!(ps_quote("C:\\it's"), "'C:\\it''s'");
    }

    #[test]
    fn multiplayer_random_vimp_session_is_cleared_and_its_logs_kept() {
        let root = std::env::temp_dir().join(format!("vil-mp-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ws = root.join("ws");
        let build = root.join("vodka");
        let data = build.join("vimp").join("Player-0690").join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("settings.ini"), "x").unwrap();
        std::fs::create_dir_all(build.join("mods")).unwrap();
        std::fs::write(build.join("vimp-play-Player-0690.log"), "game line\n").unwrap();
        std::fs::write(
            build.join("mods").join("vimp-Player-0690.log"),
            "client line\n",
        )
        .unwrap();
        std::fs::write(build.join("mods").join("vimp-Player-0690-sesion.txt"), "").unwrap();
        // A name the player picked keeps everything.
        let mine = build.join("vimp").join("Lucia");
        std::fs::create_dir_all(&mine).unwrap();
        forget_random_vimp(&ws, "vi-mp.vi-mp", &build, "Lucia", &[]);
        assert!(mine.is_dir());
        forget_random_vimp(&ws, "vi-mp.vi-mp", &build, "Player-0690", &[]);
        assert!(!build.join("vimp").join("Player-0690").exists());
        assert!(!build.join("vimp-play-Player-0690.log").exists());
        assert!(!build
            .join("mods")
            .join("vimp-Player-0690-sesion.txt")
            .exists());
        assert!(mine.is_dir());
        let game =
            std::fs::read_to_string(ws.join("logs").join("mp-vi-mp.vi-mp-game.log")).unwrap();
        assert!(game.contains("game line"));
        let client =
            std::fs::read_to_string(ws.join("logs").join("mp-vi-mp.vi-mp-client.log")).unwrap();
        assert!(client.contains("client line"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn multiplayer_vimp_play_gets_the_game_and_waits() {
        let root = std::env::temp_dir().join(format!("vil-mp-game-arg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let game = root.join("GTA6 Build");
        std::fs::create_dir_all(&game).unwrap();
        let b = Build {
            key: "skuza-oss/vodka".into(),
            repo: "skuza-oss/vodka".into(),
            name: "VODKA".into(),
            runtime: "vodka".into(),
            folder: root.join("vodka"),
            exe: root.join("vodka").join("vodka.exe"),
        };
        let e = entry("vi-mp.vi-mp").unwrap();
        let words = |game: &Path| -> Vec<String> {
            start_args(e, &b, game, Some("127.0.0.1:7788"))
                .0
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect()
        };
        // No game program there (or no game folder set): no --game, vimp's own search.
        assert!(!words(&game).contains(&"--game".to_string()));
        assert!(!words(Path::new("")).contains(&"--game".to_string()));
        std::fs::write(game.join(GAME_EXE), b"").unwrap();
        let args = words(&game);
        assert!(args.contains(&"--wait".to_string()));
        let at = args.iter().position(|a| a == "--game").unwrap();
        assert_eq!(args[at + 1], game.join(GAME_EXE).display().to_string());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn multiplayer_join_dry_run_plans_vimp_without_starting_anything() {
        let root = std::env::temp_dir().join(format!("vil-mp-dry-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ws = root.join("workspace");
        let folder = root.join("VODKA build");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("larp.exe"), b"").unwrap();
        let builds = vec![Build {
            key: "skuza-oss/vodka".into(),
            repo: "skuza-oss/vodka".into(),
            name: "VODKA".into(),
            runtime: "vodka".into(),
            folder: folder.clone(),
            exe: folder.join("larp.exe"),
        }];
        let ctx = Context {
            ws: ws.clone(),
            game: PathBuf::new(),
            ask: ServersAsk::new(&builds),
            builds,
            chosen: Some("skuza-oss/vodka".into()),
            ..Default::default()
        };
        let e = entry("vi-mp.vi-mp").unwrap();
        let address = normal_address(Some("127.0.0.1:7788".into())).unwrap();
        let mut named = ctx.clone();
        named.name = Some("Lucia".into());
        let dry = dry_run_steps(&named, e, address.clone(), None);
        let vimp = client_dir(&ws, &e.id)
            .join("vimp.exe")
            .display()
            .to_string();
        let dir = folder.display().to_string();
        assert_eq!(
            dry.commands,
            [
                vec![vimp.clone(), "install".into(), "--larp".into(), dir.clone()],
                vec![vimp.clone(), "config".into(), "name".into(), "Lucia".into()],
                vec![
                    vimp.clone(),
                    "config".into(),
                    "discord".into(),
                    "off".into()
                ],
                vec![
                    vimp.clone(),
                    "play".into(),
                    "127.0.0.1:7788".into(),
                    "--larp".into(),
                    dir.clone(),
                    "--wait".into(),
                    "--name".into(),
                    "Lucia".into(),
                    "--vimp".into(),
                    "log_upload=0".into(),
                    "--vimp".into(),
                    "log_upload_previous=0".into(),
                ],
            ]
        );
        assert_eq!(dry.name.as_deref(), Some("Lucia"));
        assert_eq!(
            dry.privacy,
            ["Joining as Lucia", "Discord status off", "Bug reports off"]
        );
        // No name saved: a new random one each time, passed the same way; never the PC's.
        let random = regex::Regex::new(r"^Player-\d{4}$").unwrap();
        let dry = dry_run_steps(&ctx, e, address.clone(), None);
        let name = dry.name.clone().unwrap();
        assert!(random.is_match(&name), "{name}");
        assert_eq!(dry.privacy[0], format!("Joining as {name} (random)"));
        let play = dry.commands.last().unwrap();
        let at = play.iter().position(|a| a == "--name").unwrap();
        assert_eq!(play[at + 1], name);
        for var in ["COMPUTERNAME", "USERNAME", "USER"] {
            if let Ok(pc) = std::env::var(var) {
                assert!(!play[at + 1].eq_ignore_ascii_case(&pc));
            }
        }
        // Discord allowed by the player: not turned off, and said so.
        let mut allowed = ctx.clone();
        allowed.allowed.insert(
            e.id.clone(),
            BTreeSet::from([privacy::What::DiscordPresence]),
        );
        let dry = dry_run_steps(&allowed, e, address.clone(), None);
        assert!(dry
            .commands
            .iter()
            .all(|c| !c.contains(&"discord".to_string())));
        assert!(dry
            .privacy
            .contains(&"Discord status: allowed by you".to_string()));
        let dry = dry_run_steps(&named, e, address, None);
        assert!(dry.install);
        assert_eq!(dry.build.as_deref(), Some("skuza-oss/vodka"));
        assert_eq!(dry.address.as_deref(), Some("127.0.0.1:7788"));
        assert!(dry
            .steps
            .iter()
            .any(|c| c.id == CheckId::Client && c.fix.is_some()));
        // Nothing was downloaded, put into the build or started: no client folder, no join log.
        assert!(!ws.join("multiplayer").exists());
        assert!(!join_log(&ws, &e.id).exists());
        assert!(join_view().is_none_or(|j| j.project != e.id));
        // A build VI-MP does not run on: no commands, and the build check says why.
        let mut other = ctx.clone();
        other.builds[0].runtime = "darner".into();
        let dry = dry_run_steps(&other, e, None, None);
        assert!(!dry.ok && dry.commands.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn multiplayer_vimp_info_is_read() {
        let online: VimpInfo = serde_json::from_str(
            r#"{"label":"x","address":"203.0.113.1:7788","online":true,"name":"Example","players":3,"max":32,"ping_ms":40,"compatible":true}"#,
        )
        .unwrap();
        assert_eq!(vimp_info_check("VI-MP", Some(online)).state, State::Ok);
        let off: VimpInfo =
            serde_json::from_str(r#"{"label":"x","address":"a:1","online":false}"#).unwrap();
        assert_eq!(vimp_info_check("VI-MP", Some(off)).state, State::Bad);
        assert_eq!(vimp_info_check("VI-MP", None).state, State::Bad);
        let full = VimpInfo {
            online: true,
            players: 8,
            max: 8,
            ping_ms: 1,
            compatible: true,
        };
        assert_eq!(vimp_info_check("VI-MP", Some(full)).state, State::Warn);
        let other = VimpInfo {
            online: true,
            players: 1,
            max: 8,
            ping_ms: 1,
            compatible: false,
        };
        assert_eq!(vimp_info_check("VI-MP", Some(other)).state, State::Bad);
    }
}
