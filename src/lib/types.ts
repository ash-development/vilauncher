// The launcher's snapshot, as src-tauri/src/launcher/view.rs sends it.

export type OutputResolution = "Default" | "P720" | "P936" | "P1080" | "P1440" | "P2160" | "Screen"

/** How hard the game is asked to give memory back (src-tauri/src/launcher.rs MemorySaver). */
export type MemorySaver = "Normal" | "Light" | "VeryLight"

export interface Graphics {
  series_s: boolean
  render_scale: number
  fix_8gb: boolean
  bright_shadows: boolean
  fullscreen: boolean
  output: OutputResolution
  memory: MemorySaver
  /** A launch profile's options (src-tauri/src/launch_profile.rs): larp's. Other builds ignore them. */
  runtime: RuntimeOptions
}

/** How a build with a launch profile (larp) is started. */
export interface RuntimeOptions {
  /** DLSS's model preset (LARP_DLSS_PRESET); null leaves larp's own (M). */
  dlss_model: DlssModel | null
  /** FSR works out the picture's brightness itself; false sets LARP_FSR_AUTO_EXPOSURE=0. */
  fsr_auto_exposure: boolean
  /** Each frame waits a moment for a pipeline still compiling (LARP_PIPELINE_WAIT_MS=8). */
  smooth_shaders: boolean
  /** Frames a second; null for the profile's default (60). */
  frame_rate: number | null
  stream_budget: boolean
  skip_intro: boolean
  /** What the player plays with: the input mode and button prompts larp's own launchers pair. */
  controls: RuntimeControls
}

/** DLSS's model presets offered (src-tauri/src/launch_profile.rs, DlssModel). */
export type DlssModel = "J" | "K" | "L" | "M"

/** larp's own game settings for a project (src-tauri/src/larp_settings.rs, View). */
export interface LarpSettingsView {
  /** larp writes its settings file at the game's first start. */
  exists: boolean
  /** The project's game runs: nothing can be changed then. */
  running: boolean
  options: LarpOption[]
}

/** One of larp's game settings: its key in the file, its section, the values offered (without "default") and the file's value. */
export interface LarpOption {
  key: string
  section: "picture" | "untested"
  choices: string[]
  value: string
}
export type RuntimeControls = "auto" | "keyboard" | "xbox" | "playstation"

/** One control VIctory reads from the keyboard (src-tauri/src/controller_keys.rs). */
export interface ControllerControl {
  id: string
  label: string
  /** The Windows virtual-key code VIctory reads for it. */
  default_key: number
  /** The key the player chose, or the default. */
  key: number
}

export interface ControllerKeys {
  on: boolean
  controls: ControllerControl[]
}

/** One DLL in VIctory-NVIDIA's mods folder (src-tauri/src/mods.rs). */
export interface ModEntry {
  /** The name the game loads it by ("example.dll"), also while it is off. */
  file: string
  /** Its name in the folder now ("example.dll", or "example.dll.off" when off): what the actions take. */
  entry: string
  on: boolean
  bytes: number
}

/** VIctory-NVIDIA's mods folder: every DLL in it is loaded at each start. */
export interface ModsView {
  folder: string
  items: ModEntry[]
  /** The game's own mouse and keyboard keys file (bindings.ini) is there. */
  bindings: boolean
}

// --- Keystone (src-tauri/src/keystone.rs) ---

/** The Mods tab (src-tauri/src/keystone.rs `View`): Keystone, the larp-family builds with their mods switch, and the game folder's mods. */
export interface KeystoneView {
  /** Keystone runs on this system (Windows only). */
  available: boolean
  installed: boolean
  /** The launcher's own copy (Install updates it), not one on the PATH. */
  managed: boolean
  version: string | null
  /** Older than 0.3.0, the first Keystone to load mods on every larp-family port. */
  outdated: boolean
  install: { state: "idle" } | { state: "downloading" } | { state: "failed"; error: string }
  /** The game folder is set: the mods live in its `mods` folder. */
  game_folder: boolean
  builds: KeystoneBuild[]
  mods: KeystoneMod[]
  /** `keystone doctor`'s findings. */
  findings: KeystoneFinding[]
  /** Why the mod list could not be read. */
  error: string | null
}

/** An installed larp-family build and whether Play loads Keystone's mods for it. */
export interface KeystoneBuild {
  repo: string
  name: string
  on: boolean
}

/** Keystone's words for a mod's state. */
export type KeystoneModState = "ok" | "broken" | "set-aside" | "disabled"

/** A mod in the game folder (`keystone list --json`, with its mod.json's name and version). */
export interface KeystoneMod {
  id: string
  name: string
  version: string | null
  state: KeystoneModState
  problems: string[]
}

export interface KeystoneFinding {
  level: "error" | "warn" | "info" | string
  what: string
  fix: string
}

// --- Multiplayer (src-tauri/src/multiplayer.rs, catalog in src-tauri/multiplayer/catalog.json, plan in docs/MULTIPLAYER.md) ---

/** What a project is: online multiplayer, online co-op, or co-op on one PC. */
export type MpKind = "multiplayer" | "coop" | "local-coop"

/**
 * How the launcher gets the game side: a Keystone mod in `<game>\mods\<id>\`, the project's own
 * launcher or installer (opened as it is), files laid over a build's folder with the project's own
 * start program, or not at all (listed with a link, as it needs something the launcher can't set up).
 */
export type MpHow = "keystone" | "launcher" | "overlay" | "listed"

/** What the survey found that a player should know before Install; the window words each one. */
export type MpNote =
  | "account"
  | "closed-source"
  | "source-lags"
  | "preview"
  | "self-updates"
  | "steam-presence"
  | "game-addresses"
  | "firewall"
  | "exact-runtime"
  | "needs-other-mod"
  | "closed-relay"
  | "noncommercial"

/**
 * Privacy for multiplayer (docs/MULTIPLAYER.md "Privacy and streamer mode"). Safe by default:
 * the launcher never hands a client the PC's or the Windows user's name, and turns off what each
 * client lets it turn off (presence on Discord/Steam, background uploads) before every start.
 */
export interface MpPrivacy {
  /** The name other players see; null (left empty): each Join uses a new random name. */
  name: string | null
  /** An example random name such as "Player-4821" (placeholder), never derived from the PC. */
  suggested: string
  /** Streamer mode: addresses and folders are hidden on screen and in copied reports. */
  streamer: boolean
  /** The player has read "What others can see" before their first public server. */
  public_ack: boolean
}

/** Something a client does with the player's data, and what the launcher did about it. */
export interface MpPrivacyItem {
  what:
    | "name"
    | "discord-presence"
    | "steam-presence"
    | "bug-upload"
    | "crash-upload"
    | "telemetry"
    | "account"
    | "self-update"
    | "relay"
    | "voice"
    | "address"
  /**
   * off: the launcher turned it off for this client; set: the launcher sets it (the name);
   * on: it stays on and the launcher cannot change it (said plainly); own: the client asks
   * for it in its own window (e.g. its own name field).
   */
  state: "off" | "set" | "on" | "own"
  /** One translated line, e.g. "Discord status: off (set by the launcher)". */
  line: string
  /**
   * The player may let the client do this again (only for items the launcher turns off): for a
   * launcher or server that refuses to work with it off. Off by default; turning it on warns first.
   */
  can_allow: boolean
  /** The player let the client do it (the launcher no longer turns it off for this project). */
  allowed: boolean
}

/** The Multiplayer tab (multiplayer.rs `View`). */
export interface MpView {
  privacy: MpPrivacy
  /** The catalog's survey date (YYYY-MM-DD). */
  checked: string
  /** The game folder is set (Keystone clients live in its `mods` folder). */
  game_folder: boolean
  /** Keystone is on this PC (Keystone clients need it). */
  keystone: boolean
  projects: MpProject[]
  /** Servers the launcher started that still run. */
  hosting: MpHosting[]
  setup: MpSetup
  /** The Join sheet while it is open, else null. */
  join: MpJoin | null
  /** Builds whose mods folder holds more than one project's multiplayer client (they fight). */
  clashes: MpClash[]
}

/** How far the launcher drives a project (docs/MULTIPLAYER.md "Play online"). */
export type MpAuto = "full" | "until-game" | "guided"

export type MpCheckId =
  | "internet"
  | "github-limit"
  | "lists"
  | "build"
  | "client"
  | "client-version"
  | "clash"
  | "server"
  | "host-port"
  | "host-firewall"
  | "host-reachable"

export type MpCheckState = "ok" | "warn" | "bad" | "running" | "skipped"

/** One check, worded by Rust (translated); at most one fix. */
export interface MpCheck {
  id: MpCheckId
  state: MpCheckState
  line: string
  fix: MpFix | null
}

export type MpFix =
  | { kind: "retry" }
  | { kind: "install"; project: string }
  | { kind: "update"; project: string; to: string | null }
  | { kind: "set-aside"; project: string; repo: string }
  | { kind: "put-back"; project: string; repo: string }
  | { kind: "pick-build" }
  | { kind: "firewall"; project: string }
  | { kind: "network-settings" }
  /** A failed Join of a project with privacy switches applied: open its Privacy group to review them. */
  | { kind: "review-privacy"; project: string }

/** "Play online with <build>": the chosen build and the checks for it. */
export interface MpSetup {
  /** The chosen build's repo; null until one is picked (the first playable is suggested). */
  build: string | null
  checks: MpCheck[]
  /** Unix seconds of the last full run. */
  checked_at: number | null
}

/** The Join sheet (`mp_join` starts it, `mp` polls it in `MpView.join`). */
export interface MpJoin {
  project: string
  address: string | null
  server_name: string | null
  state: "working" | "waiting-game" | "done" | "failed"
  steps: MpCheck[]
  /** What the player does now, e.g. "Press F8 in game and paste the address (copied)". */
  hint: string | null
  /** After the game closed: what its log says went wrong. */
  problem: MpProblem | null
}

export interface MpProblem {
  code:
    | "version-mismatch"
    | "server-full"
    | "timed-out"
    | "refused"
    | "banned"
    | "wrong-password"
    | "needs-account"
    | "game-version"
    | "client-crashed"
    | "quarantined"
    | "unknown"
  /** The log line it came from, scrubbed. */
  line: string | null
  log_index: number | null
}

export interface MpClash {
  repo: string
  /** The build's name. */
  name: string
  /** Names of the projects whose client files were found there. */
  projects: string[]
}

/** The server browser (multiplayer.rs `servers`): every project's public list in one. */
export interface MpServers {
  servers: MpServerEntry[]
  /** One per list read: whether it answered. */
  lists: { project: string; name: string; ok: boolean; count: number; error: string | null }[]
  /** Unix seconds when the lists were read. */
  read_at: number
}

export interface MpServerEntry {
  /** Catalog id of the project whose client joins it. */
  project: string
  name: string
  /** Plain text, trimmed; null when the list has none. */
  description: string | null
  /** host:port as the list gives it (checked). */
  address: string
  players: number
  max_players: number | null
  version: string | null
  tags: string[]
  official: boolean
  /** Password, whitelist or account needed. */
  locked: boolean
  /** https only. */
  website: string | null
  /** A `vimp://` / `americasm://` link built from the checked address; null: copy the address instead. */
  join_link: string | null
  /** The project runs on one of the player's installed builds. */
  playable: boolean
  /** It is the player's own server the launcher started. */
  mine: boolean
}

export interface MpProject {
  id: string
  name: string
  team: string
  /** `owner/name` on GitHub; null for a project on its own site. */
  repo: string | null
  /** The source or home page. */
  url: string
  license: string
  kind: MpKind
  how: MpHow
  /** How far the launcher drives it: everything, up to the open game, or guided. */
  auto: MpAuto
  /** What it does with the player's data and what the launcher did about each (shown before Install). */
  privacy: MpPrivacyItem[]
  /** Runtime ids it says it runs on (`cnf-larp`, `vodka`, `victory`, `revictory`, `darner`, `*` for any). */
  runtimes: string[]
  /** The player's installed builds it runs on, by the build's runtime. Empty: none of theirs. */
  builds: MpBuild[]
  notes: MpNote[]
  /** The public server list's page, if the project has one. */
  servers_page: string | null
  /** The client the launcher installed, if any. */
  installed: string | null
  /** The newest release's tag, once read (null before, or when it has no release). */
  latest: string | null
  /** A newer release than `installed` exists. */
  update: boolean
  /** Install / update / remove, as it runs. */
  job: MpJob
  /** The project has a server the launcher can run on this system. */
  server: MpServer | null
  logs: MpLog[]
}

/** A build of the player's that the project runs on; for a Keystone client, whether Play loads it. */
export interface MpBuild {
  repo: string
  name: string
  runtime: string
  /** Keystone clients: Play of this build loads this client (and no other multiplayer client). */
  on: boolean
}

export type MpJob =
  | { state: "idle" }
  | { state: "working"; what: "install" | "update" | "remove" | "server"; done: number | null }
  | { state: "failed"; error: string }

export interface MpServer {
  /** The server program is downloaded. */
  installed: boolean
  version: string | null
  running: boolean
  ports: { port: number; proto: "udp" | "tcp" }[]
}

export interface MpHosting {
  id: string
  name: string
  ports: { port: number; proto: "udp" | "tcp" }[]
  /** Seconds since the server started. */
  up: number
}

/** A log file the project documents (or the launcher's own for its server). */
export interface MpLog {
  name: "client" | "launcher" | "server"
  /** Shown shortened: the player's folders become %LOCALAPPDATA% and the like. */
  path: string
  exists: boolean
  /** Unix seconds of the last change, when it exists. */
  modified: number | null
}

export interface ScriptOptions {
  ray_tracing: boolean
  probe_rays: boolean
  hooks: boolean
}

export interface LaunchPreset {
  name: string
  args: string
  switches: string | null
  script_options: ScriptOptions | null
  projects?: string[]
  repo_script?: string | null
}

/** The player's PC, as the launcher found it (src-tauri/src/system.rs). */
export interface SystemInfo {
  gpus: { name: string; vendor: "NVIDIA" | "AMD" | "Intel" | "Apple" | "Other"; vram_gb: number | null }[]
  ram_gb: number | null
  cpu: string | null
  cpu_cores: number | null
  /** Running under Rosetta 2 (a translated process on Apple silicon). */
  translated?: boolean
  /** Windows only (null elsewhere): the most memory programs may commit (RAM plus page file), in GB. */
  commit_limit_gb?: number | null
  /** Windows only: the memory committed right now, in GB. */
  commit_used_gb?: number | null
  /** The OS version ("10.0.26100", the macOS version, the Linux kernel's release). */
  os_version?: string | null
  /** What the main card's Direct3D 12 offers (src-tauri/src/platform/d3d12.rs); null fields: not known (always, off Windows). */
  graphics?: { mesh_shaders: boolean | null; upload_heaps: boolean | null; shader_model: string | null; windows_build: number | null } | null
}

/**
 * One Play, measured (src-tauri/src/session_record.rs). The keys are the community benchmark's
 * ("bench-v1"); null means not known.
 */
export interface SessionRecord {
  /** When the Play started, in seconds since 1970 (local only). */
  at: number
  /** "git:<commit>" or "zip:<sha-256 of the imported archive>"; null when not known. */
  b: string | null
  os: string
  osb: string | null
  /** The Mac runner ("crossover", "wine"); null when native. */
  run: string | null
  gpu: string | null
  gvend: "nvidia" | "amd" | "intel" | "apple" | "other"
  drv: string | null
  vram: number | null
  ram: number | null
  cpu: string | null
  cfg: {
    rt: boolean | null
    up: string | null
    fg: boolean | null
    preset: string | null
    scale: number | null
    ss: boolean | null
    msav: string | null
  }
  /** Frame rate after the 2-minute warm-up; null without renderer readings. */
  fps: {
    n: number
    t0: number
    t1: number
    avg: number
    med: number
    p5: number
    p1: number
    /** Percent of readings per band (60+, 30-60, 20-30, 10-20, 5-10, under 5), summing to 100. */
    bands: number[]
    /** Measured median seconds between readings. */
    iv: number | null
  } | null
  /** Seconds played, summed over the F1 menu's restarts. */
  len: number
  exit: "ok" | "crash" | "stopped" | "killed" | "unknown"
  code: number | null
  signal: number | null
  /** Starts in this Play (1 plus the F1 menu's restarts). */
  starts: number
  /** Peak memory of the game's process in GB; vram is sampled (approximate). */
  mem: { ram: number | null; vram: number | null; vlim: boolean | null }
  tel: {
    rv: string | null
    ttff: number | null
    shp: number | null
    pmade: number | null
    ploaded: number | null
    prej: number | null
    prefused: number | null
    mguard: number | null
    devrm: number | null
    dips: number | null
  } | null
  diag: { kp: string[] | null; fix: string[] | null; agi: string | null; sw: number | null } | null
}

/** A possible setting for this PC (src-tauri/src/known_problems.rs). `recommended` only for two-machine A/B evidence. */
export interface AdviceItem {
  id: string
  switch: string
  summary: string
  source: string
  recommended: boolean
}

export interface Project {
  name: string
  repo: string
  owner: string | null
  gpu: string[]
  fps: number | null
  personal_fps: number | null
  playtime: string | null
  /** The playtime in seconds, to sort by. */
  playtime_secs: number
  /** The playtime of the last 14 days, written like `playtime`. */
  recent_playtime: string | null
  /** When it was last played, in seconds since 1970. */
  last_played: number | null
  /** Seconds played in each hour of the last 12 weeks: [UTC hour since 1970, seconds] (src/lib/playtime.ts groups them into the player's days). */
  play_hours: [number, number][]
  /** The last measured sessions, newest last (at most 20; src-tauri/src/session_record.rs). */
  sessions: SessionRecord[]
  build_job: Snapshot["job"] | null
  render: number | null
  verified: boolean
  /** The player marked it as a favourite. */
  favorite: boolean
  /** The player watches it. */
  watched: boolean
  summary: string
  /** What works, from the tracker. */
  highlights: string[]
  /** What still stops it, from the tracker. */
  blockers: string[]
  /** The branch a git project is built from: the player's choice, else the feed's. */
  branch: string | null
  /** Whether the player chose `branch`. */
  branch_chosen: boolean
  /** Possible settings for this PC (known_problems.rs); only Apply sets one. */
  advice: AdviceItem[]
  listing: {
    id: string | null
    /** Its page on actiVIty, when actiVIty lists it: link to it wherever its numbers show. */
    url: string | null
    /** What actiVIty says about it (src-tauri/src/activity_api.rs `BuildInfo`); null when actiVIty doesn't list it. */
    activity: ActivityInfo | null
    /** Why VIPortLive took it down, when it did. */
    nuked: string | null
    /** A copy of the repo on another git host: installs and updates come from it while GitHub no longer has the repo. */
    mirror: string | null
    tier: string | null
    stars: number | null
    commits7d: number | null
  }
  /** Memory the author reported it using, read from the summary; null when not said. */
  reported: { ram_gb: number | null; vram_gb: number | null; commit_gb: number | null }
  /** Whether the PC's commit limit is short of the author's peak commit plus the margin; null when either is not known. */
  commit_short: boolean | null
  custom: boolean
  kind: "git" | "zip" | "local"
  /** The program's format, when there is one: a Windows program needs a runner on a Mac. */
  binary: "windows" | "native" | "script" | "unknown" | null
  web_url: string | null
  installed: boolean
  checking: boolean
  built: string | null
  /** Identity of the build currently installed, when local FPS data exists. */
  build_identity?: string | null
  update: string | null
  /** The build before the last update, when it can be restored: its commit ("" if not recorded). */
  previous_build: string | null
  /** Installed from its GitHub release, as the launcher can't build its source (src-tauri/src/release.rs); `built` and `update` are then release tags. Kind "repo": a ready-made program in the repo's own files, versioned by commit as a build is. With `source`, installed from a download link instead (src-tauri/src/download.rs); kind "source" is then a downloaded source tree built here. */
  release: {
    tag: string
    asset: string
    kind: "zip" | "program" | "setup" | "msi" | "repo" | "source"
    source?: DownloadSource | null
  } | null
  /** The project's own launcher (Vesper's VesperLauncher): on this PC (ready), or fetched from its release when opened. */
  own_launcher: { name: string; ready: boolean } | null
  standalone: boolean
  runnable: boolean
  /** The installed program's launch profile (src-tauri/src/launch_profile.rs), e.g. "larp". */
  launch_profile: string | null
  /** ReShade beside the program of a build with a launch profile, on Windows (src-tauri/src/reshade.rs). */
  reshade: ReshadeView | null
  activity: {
    updated_ago: string
    /** Only how long ago ("3 days ago"), for a row already labelled Updated. */
    updated_when: string
    pending: string | null
    new_install: boolean
    last_run: string | null
    /** The build has not run since it was made: its first minutes are slow while shaders compile. */
    warm_up: boolean
  } | null
  launch: {
    args: string | null
    switches: string | null
    script_options: ScriptOptions | null
    script_state: ScriptOptions
    selected_preset: string | null
    graphics: Graphics
    graphics_override: boolean
    keep_game_settings: boolean
    play_opens_own_launcher: boolean
    notes: string
  }
}

/** Which compatibility runner starts Windows builds on a Mac. */
export type RunnerKind = "none" | "crossover" | "wine" | "proton"

/** The player's runner settings, as the launcher saves them (runner.rs). */
export interface MacRunnerChoice {
  kind: RunnerKind
  /** CrossOver: the bottle's name. */
  bottle: string
  /** Wine: its program and prefix folder. */
  wine: string
  prefix: string
  /** Let the game's DLSS run through the runner's MetalFX. */
  metalfx: boolean
  /** NVIDIA's Streamline files for that DLSS path, from the player's own download. */
  streamline_dir: string
  /** Linux: the Proton folder chosen; empty for the newest found. */
  proton: string
}

export interface MacRunner extends MacRunnerChoice {
  /** Why the chosen runner cannot start anything, or null. */
  problem: string | null
  crossover: boolean
  bottles: string[]
  found_wine: string | null
  streamline_ok: boolean
  /** Linux: the Proton installs found, best first (the first is used unless one is chosen). */
  protons: { path: string; name: string }[]
}

export interface Snapshot {
  version: string
  /** The language the launcher's messages in this snapshot are in (src/i18n/locales.ts). */
  locale: string
  notice_accepted: boolean
  brand: { name: string; team: string; site: string; site_label: string; /** Where players can support the launcher's maker (src-tauri/src/brand.rs `SUPPORT`). */ support: string; support_label: string; source: string; platform: "windows" | "macos" | string; /** The build has a Discord application ID (src-tauri/src/brand.rs): the Discord setting shows. */ discord: boolean }
  list: { status: "loading" | "error" | "ready"; error: string | null; items: Project[] }
  custom: Project[]
  selected: string | null
  settings: {
    proxy_url: string
    game_dir: string
    workspace: string
    install_dir_custom: boolean
    /** Where the shader and pipeline caches are; each build has its own folder inside. */
    cache_dir: string
    cache_dir_custom: boolean
    /** Where builds play their saves from: the shared folder, or the install folder's data (one per build). */
    saves_dir: string
    saves_shared: boolean
    warm_before_play: boolean
    /** Play the game played last (or the only one installed) when the launcher opens (#313). */
    play_on_open: boolean
    /** Off by default: the in-game bar over the game while it plays (src-tauri/src/ingame_bar.rs, Windows only). */
    ingame_bar: boolean
    /** The keys that close the game from inside it, as Stop does (src-tauri/src/quit_hotkey.rs, Windows only): "Alt+F4" by default, "Ctrl+Shift+Q", or "off". */
    quit_hotkey: string
    warm_pipelines: boolean
    launch_args: string
    extra_env: string
    graphics: Graphics
    nvidia: { busy: boolean; status: string | null; ready: boolean; got_mb: number; total_mb: number; dir: string }
    fsr_dll: string | null
    fsr_ok: boolean
    /** Windows builds on a Mac: the compatibility runner and MetalFX. Empty off macOS. */
    mac_runner: MacRunner
    gpu_filter: number
    show_nuked: boolean
    /** 0 VIPortLive's order, 1 name, 2 frame rate, 3 stars, 4 recent commits. */
    list_sort: number
    include_exact_60_fps: boolean
    /** Offer to track an installed game seen running that the launcher did not start. */
    detect_running_games: boolean
    /** Count the time the player is away as playtime (off: the clock stops after 15 minutes without input). */
    keep_idle_time: boolean
    /** 0 all, 1 tracked, 2 watchlist. */
    list_tier: number
    spec_ram_gb: number | null
    spec_vram_gb: number | null
    backgrounds_dir: string
    skip_update_warning: boolean
    /** Off by default. Turning it on needs the "agent-access" warning first. */
    save_protection: boolean
    agent_access: boolean
    /** Settings › Developer: Developer mode, its logs and builds, the agent kit and the tools. */
    developer: DeveloperView
    /** Warnings the player accepted. */
    acknowledged: ResponsibilityId[]
    /** Projects (repo) the player said they trust, asked before each one's first install. */
    trusted: string[]
    /** The player's language ("en", "zh-TW", "zh-CN"); null follows the system. */
    language: string | null
    /** Off by default: the keyboard drives the game's controller controls while victory.exe is in front. */
    controller_keys: ControllerKeys
    /** VIctory-NVIDIA's mods folder; null where there is none (off Windows). */
    mods: ModsView | null
    /** Off by default: PS4 and PS5 pads play as Xbox pads through the launcher's xinput1_4.dll (src-tauri/src/pad_bridge.rs). */
    ps_pads: { on: boolean; available: boolean }
    /** Off by default: on, no prompt to share a session when one ends (sharing stays a click on its report). */
    never_ask_share?: boolean
    /** Off by default: Discord shows that the launcher is open, or the listed build being played and for how long (src-tauri/src/discord.rs). */
    discord_presence?: boolean
  }
  /** Chosen folders on a drive that is not connected now (an unplugged external SSD). */
  offline: OfflineFolder[]
  files: {
    chosen: boolean
    ok: boolean
    empty: boolean
    unplugged: boolean
    missing: string[]
    searching: boolean
    find_error: string | null
  }
  tools: { ready: boolean; missing: string[] } | null
  job: {
    running: boolean
    generation: number
    repo: string | null
    /** What the job is doing, in the player's language. */
    stage: string
    /** The stage as a fixed word to act on; `stage` is only for showing. */
    stage_kind: StageKind
    failed: boolean
    stoppable: boolean
    /** How far the stage is, while the job runs, when its tools say; null otherwise. */
    progress: JobProgress | null
    log_lines: number
    import_error: string | null
  }
  active_builds: number
  /** The same job for several projects, one after another (src-tauri/src/launcher/bulk.rs). */
  bulk: {
    kind: BulkKind
    running: boolean
    total: number
    done: number
    /** The projects still waiting, in the order they start: Install or Update pressed while another project builds joins them. */
    waiting: string[]
    /** The project at work. */
    current: string | null
    /** `reason`: why it was not started; null: its job failed, see its log. */
    failed: { repo: string; reason: string | null }[]
  } | null
  updater: {
    state: "idle" | "checking" | "current" | "available" | "downloading" | "downloaded" | "failed"
    tag: string | null
    error: string | null
    restart_error: string | null
    releases: string
    /** Update downloads and installs here (Windows, macOS); false on Linux, where it opens the release's page. */
    self_update: boolean
    /** Bytes of the update downloaded so far, and its size (0 before the download starts). */
    got: number
    total: number
    /** While GitHub limits requests from this network ("failed"): until when, in Unix ms. */
    limited_until: number | null
  }
  pending_move: [string, string] | null
  presets: LaunchPreset[]
  backgrounds: string[]
  /** Null while the launcher is still looking. */
  system: SystemInfo | null
  /** Play on open (#313): the game to count down to, once, at the launcher's start; null otherwise. */
  autoplay: string | null
  /** An installed game seen running that the launcher did not start (src-tauri/src/launcher/detect.rs): the window asks whether to track it. */
  detected_run: DetectedRun | null
}

export interface DetectedRun {
  repo: string
  /** The program's file name. */
  name: string
  pid: number
}

export type BulkKind = "install" | "update" | "warm" | "uninstall"

/** How far a job's stage is, read from its tools' output (src-tauri/src/progress.rs). `total` null: unknown. */
export interface JobProgress {
  phase: ProgressPhase
  done: number
  total: number | null
  /** What could not be made (shaders that do not translate, pipelines that failed). */
  failed: number
}

export type ProgressPhase = "receiving" | "resolving" | "checking_out" | "compiling" | "translating" | "pipelines" | "storing"

/** What a job's stage is about (src-tauri/src/launcher/view.rs, `stage_kind`). */
export type StageKind =
  | "update_failed"
  | "failed"
  | "none"
  | "playing"
  | "downloading"
  | "building"
  | "warming"
  | "installing_tools"
  | "uninstalling"
  | "moving"
  | "importing"
  | "checking"
  | "queued"
  | "other"

export interface LogView {
  from: number
  lines: string[]
  omitted: number
}

export interface SaveOption {
  title: string
  detail: string
  kind: "continue" | "fresh" | "copy"
  path: string | null
  source: string | null
  /** Where this choice's save is: the active save's folder, where new profiles go, or the copy's. */
  folder?: string | null
}

export interface SavesList {
  has_current: boolean
  this_build: SaveOption[]
  other_builds: SaveOption[]
  favorites: SaveOption[]
}

/** A slot of an Xbox save folder (save_wgs.rs); `modified` in Unix seconds. */
export interface WgsSlot {
  name: string
  display: string
  modified: number | null
  bytes: number
  /** This build's save has a slot of that name, which importing replaces. */
  replaces: boolean
}

export interface WgsScan {
  folder: string
  slots: WgsSlot[]
  skipped: { name: string; reason: "missing" | "damaged" | "unsupported" }[]
}

/** A copy of a build's save, made before an import, a restore or a rename changed it; `at` in Unix seconds. */
export interface SaveBackup {
  id: string
  at: number
  /** modded: the saves an older larp mod loader kept in the build's folder, copied before an update or removal. */
  reason: "import" | "restore" | "rename" | "modded"
  bytes: number
}

/** A folder another launcher keeps the game's saves in (save_transfer.rs); `newest` in Unix seconds. */
export interface SaveSource {
  /** Its title folder (`…952987A`), sent back to import from it. */
  path: string
  kind: "larp" | "larp_env" | "darner" | "ignition" | "fork" | "folder"
  /** The folder's own name, for a larp fork or a picked folder. */
  name: string
  saves: number
  newest: number | null
  bytes: number
  /** How many of its slots replace one of this build's. */
  replaces: number
  /** It has a `storage` folder, copied with the saves. */
  storage: boolean
}

/** A slot of a build's active save; `modified` in Unix seconds. */
export interface SaveSlot {
  /** Its folder below `saves`, sent back to rename it or read its picture. */
  id: string
  /** The name the game shows. */
  display: string
  modified: number | null
  bytes: number
}

/** A switch as the build's own list describes it (switch_guide.rs; KLBF Lab's launch-options.json). */
export interface GuideSwitch {
  name: string
  values: string
  default: string
  category: string
  summary: string
  expect: string
  /** "safe", "experimental" or "debug only" in KLBF Lab's list. */
  risk: string
}

export interface SwitchGuide {
  switches: GuideSwitch[]
  /** Switches suggested for this PC (8 GB cards), with the value to add. */
  suggested: { name: string; value: string }[]
}

export interface PlayChoice {
  options: { title: string; detail: string }[]
  recommended: number | null
}

export type PlayNext = { next: "presets"; choice: PlayChoice } | { next: "saves" } | { next: "started" } | { next: "admin" } | { next: "download_launcher"; name: string }

export type SaveChoice = { kind: "continue" } | { kind: "fresh" } | { kind: "copy"; path: string }

/** Everything the window can ask the launcher to do (src-tauri/src/launcher/actions.rs). */
/** A problem report: the GitHub issue links and the full text (src-tauri/src/report.rs). */
export interface ReportView {
  title: string
  text: string
  launcher_url: string
  build_url: string | null
}

/** Disk use of the workspace (src-tauri/src/storage.rs). Sizes are in bytes. */
export interface StorageView {
  total_bytes: number
  other_bytes: number
  free_bytes: number | null
  projects: {
    slug: string
    /** The repo to pass back to clear_cache / clear_previous. */
    repo: string
    label: string
    sources: number
    builds: number
    previous: number
    cache: number
    /** Saves and profiles: kept, never cleared. */
    saves: number
  }[]
}

/** An add-on for a project, as the `addons` action lists it (src-tauri/src/launcher/actions.rs, AddonView). */
export interface AddonView {
  id: string
  name: string
  summary: string
  /** What turning it on changes, shown before the player confirms. */
  warning: string
  source: string
  source_url: string | null
  /** The porting guide, for a project the patches don't fit. */
  guide_url: string | null
  /** The commit the patches were cut against. */
  base: string | null
  /** `NAME=value` lines. */
  switches: string[]
  on: boolean
  /** Whether the project's history has `base`; null when that can't be told (not installed). */
  fits: boolean | null
}

/** The warnings a player must accept before a risky step. Mirrors the Rust whitelist. */
/** Where a download project came from (download.rs Source). */
export interface DownloadSource {
  link: string
  host: string
  file: string
  key: string | null
  sha256: string | null
}

export type GpuMaker = "nvidia" | "amd" | "intel"

/** One sign of the card maker a file is made for, strongest kind first (download.rs Clue). */
export interface DownloadClue {
  vendor: GpuMaker
  kind: "dll" | "program" | "cargo" | "name" | "key" | "text"
  /** What was found (a file name, a word), shown as it is. */
  detail: string
}

/** A file a download link offers (download.rs Candidate). */
export interface DownloadFile {
  key: string | null
  name: string
  url: string
  size: number | null
  sha256: string | null
  format: "zip" | "program" | "setup" | "msi"
  version: string | null
  /** A helper that comes with the build (a launcher, scripts), not offered by default. */
  extra: boolean
  clues: DownloadClue[]
  /** The card maker its clues point to, when one scores above the others. */
  leans: GpuMaker | null
}

/** What a link in Add a build is (main.rs probe_link). */
export type LinkProbe =
  | { kind: "git" }
  | {
      kind: "download"
      name: string
      version: string | null
      host: string
      link: string
      files: DownloadFile[]
      chosen: number | null
      /** "system": the clues did not tell, and its name fits this PC's Windows and processor. */
      decision: "only" | "matched" | "neutral" | "unsure" | "system"
      vendor: GpuMaker | null
    }

export type ResponsibilityId = "import-repo" | "agent-access" | "agent-patch" | "dev-mode" | "agent-auto-approve"

/** Where a developer tool's install is (src-tauri/src/dev_tools.rs). */
export type DevToolInstall = { state: "running" } | { state: "done" } | { state: "failed"; error: string }

/** A recommended or optional developer tool. `name` is the product's own name. */
export interface DevToolView {
  id: string
  name: string
  tier: "recommended" | "optional"
  found: boolean
  /** The launcher can install it here; otherwise only its page opens. */
  installable: boolean
  page: string
  install: DevToolInstall | null
}

/** A chosen folder whose drive is not connected; `drive` is "D:" or a Mac volume's name. */
export interface OfflineFolder {
  what: "install" | "cache" | "saves" | "game"
  path: string
  drive: string
}

/** What builds need around them on this PC (src-tauri/src/runtime_deps.rs). Names are the parts' own. */
export interface RuntimeReport {
  system: "windows" | "macos" | "linux"
  deps: { id: string; name: string; found: boolean; detail: string | null; required: boolean }[]
  program: string | null
  program_kind: "windows" | "native" | null
  libraries: { name: string; path: string | null }[]
  notes: string[]
}

/** One thing an agent run did (src-tauri/src/agent_runner.rs Event). */
export type AgentEvent =
  | { kind: "text"; text: string }
  | { kind: "tool"; name: string; args: string }
  | { kind: "result"; text: string; error: boolean }
  | { kind: "approval"; id: string; tool: string; args: string; summary: string; detail: string | null }
  /** The answer to an approval: the player's, "auto" when approved automatically, or a lapse. */
  | { kind: "answer"; id: string; approved: boolean; note: string | null }
  | { kind: "error"; text: string }
  | { kind: "done"; code: number | null; stopped: boolean }

/** Settings › Developer › Agent runner. `agents` are the ones on the PATH; `agent` the one a run uses. */
export interface AgentRunnerView {
  on: boolean
  agent: string | null
  agents: { id: string; name: string }[]
  auto_approve: boolean
  run: {
    repo: string
    agent: string
    running: boolean
    /** Every event so far; the window asks for the new ones (agentEvents). */
    events: number
    /** Approval requests waiting for the player, by id. */
    pending: string[]
  } | null
}

/** The run's events from number `from` on, as LogView gives a job's lines. */
export interface AgentEventsView {
  from: number
  events: AgentEvent[]
  omitted: number
}

/** Settings › Developer (src-tauri/src/launcher/view.rs DeveloperView). */
export interface DeveloperView {
  on: boolean
  keep_log_history: boolean
  verbose_builds: boolean
  diagnostics_builds: boolean
  logs_dir: string
  /** The agent kit's folder (agent tool, MCP server, guide), written while Developer mode is on. */
  kit_dir: string | null
  tools: DevToolView[]
  /** The agent runner (src-tauri/src/agent_runner.rs), while Developer mode is on. */
  agent_runner?: AgentRunnerView | null
  /** Settings › Developer › Test harness is on (src-tauri/src/harness.rs). */
  harness_on: boolean
  /** The newest harness verdict of any project, while Developer mode and the harness are on. */
  harness_last: HarnessSummary | null
}

export type HarnessResult = "pass" | "fail" | "error"

/** A test harness verdict as the window lists it (harness.rs Summary). */
export interface HarnessSummary {
  /** Its file's name in logs/harness/. */
  file: string
  repo: string
  scenario: string
  result: HarnessResult
  /** Unix seconds. */
  finished_at: number
  duration_s: number
  reasons: string[]
}

/** A test harness scenario (harness.rs Scenario). */
export interface HarnessScenario {
  name: string
  description: string
  timeout_s: number
  min_alive_s: number
  pass_markers: string[]
  fail_markers: string[]
  env: Record<string, string>
  args: string[]
  source: "builtin" | "repo" | "workspace"
}

/** What `harness_scenarios` answers: the scenarios, and the scenario files that were skipped. */
export interface HarnessScenarios {
  scenarios: HarnessScenario[]
  problems: string[]
}

/** A program running now, offered by Track a running program (`running_programs`). */
export interface RunningProgram {
  pid: number
  name: string
  /** It is, or runs from the folder of, the project's program. */
  suggested: boolean
  instances: number
}

/** What `running_programs` answers: the programs, and whether the frame rate can be read here. */
export interface RunningPrograms {
  programs: RunningProgram[]
  /** "needs_admin": on Windows, but not as administrator (`restart_as_admin` fixes that). */
  frame_rate: "ok" | "needs_admin" | "unsupported"
  /** Windows did not list the programs in time: ask again. */
  timed_out?: boolean
}

export type Action =
  | { type: "select"; repo: string | null }
  | { type: "refresh_projects" }
  | { type: "reset_personal_fps"; repo: string }
  | { type: "set_include_exact60_fps"; include: boolean }
  | { type: "set_keep_idle_time"; keep: boolean }
  | { type: "set_gpu_filter"; value: number }
  | { type: "set_list_options"; show_nuked: boolean; sort: number; tier: number }
  | { type: "report"; repo: string }
  | { type: "diagnostic_summary"; repo: string }
  | { type: "open_link"; url: string }
  | { type: "set_spec"; ram_gb: number | null; vram_gb: number | null }
  | { type: "check_repo"; repo: string }
  | { type: "install"; repo: string }
  | { type: "later"; repo: string; remote: string }
  | { type: "set_favorite"; repo: string; on: boolean }
  | { type: "set_watched"; repo: string; on: boolean }
  | { type: "start_bulk"; kind: BulkKind; repos: string[] }
  | { type: "stop_bulk" }
  | { type: "move_queued"; repo: string; up: boolean }
  | { type: "unqueue"; repo: string }
  | { type: "cancel_autoplay" }
  | { type: "play"; repo: string }
  | { type: "confirm_preset"; repo: string; index: number | null }
  | { type: "start_with_save"; repo: string; choice: SaveChoice }
  | { type: "warm"; repo: string }
  | { type: "running_programs"; repo: string }
  | { type: "track"; repo: string; pid: number }
  | { type: "skip_admin_prompt"; repo: string }
  | { type: "decline_detected_run"; pid: number }
  | { type: "set_detect_running_games"; enabled: boolean }
  | { type: "restart_as_admin" }
  | { type: "delete_session"; repo: string; at: number }
  | { type: "open_own_launcher"; repo: string }
  | { type: "fix"; repo: string }
  | { type: "clear_shader_cache"; repo: string }
  | { type: "set_shader_heap"; repo: string }
  | { type: "rollback"; repo: string }
  | { type: "install_version"; repo: string; version: string }
  | { type: "set_update_warning"; show: boolean }
  | { type: "set_save_protection"; enabled: boolean }
  | { type: "set_agent_access"; enabled: boolean }
  | { type: "set_developer"; developer_mode?: boolean; keep_log_history?: boolean; verbose_builds?: boolean; diagnostics_builds?: boolean }
  | { type: "install_dev_tool"; id: string }
  | { type: "dev_run"; repo: string }
  | { type: "harness_run"; repo: string; scenario: string; minutes?: number }
  | { type: "harness_scenarios"; repo: string }
  | { type: "harness_results"; repo?: string; last?: number }
  | { type: "harness_open"; file: string }
  | { type: "set_harness"; on: boolean }
  | { type: "runtime_deps"; repo?: string }
  | { type: "open_dev_tool_page"; id: string }
  | { type: "install_agent_skill" }
  | { type: "set_agent_runner"; on?: boolean; agent?: string; auto_approve?: boolean }
  | { type: "agent_start"; repo: string; prompt: string }
  | { type: "agent_stop" }
  | { type: "agent_approve"; id: string; approved: boolean }
  | { type: "set_controller_keys"; on: boolean }
  | { type: "set_ps_pads"; on: boolean }
  | { type: "set_controller_key"; control: string; key: number | null }
  | { type: "acknowledge"; id: ResponsibilityId }
  | { type: "trust_project"; repo: string }
  | { type: "uninstall"; repo: string }
  | { type: "find_builds"; folder: string }
  | { type: "adopt_builds"; builds: { folder: string; repo: string }[] }
  | { type: "stop" }
  | { type: "remove_custom"; repo: string }
  | { type: "add_repo_link"; link: string }
  /** Adds a download link and installs it; `file` is the chosen file's manifest key or name. */
  | { type: "add_download"; link: string; file?: string | null; name?: string | null }
  | { type: "import_build_zip"; path: string }
  | { type: "dismiss_import_error" }
  | { type: "install_tools" }
  | { type: "set_game_dir"; path: string }
  | { type: "find_game_files" }
  | {
      type: "set_settings"
      patch: Partial<{ warm_before_play: boolean; play_on_open: boolean; ingame_bar: boolean; quit_hotkey: string; warm_pipelines: boolean; launch_args: string; extra_env: string; proxy_url: string }>
    }
  | { type: "set_default_graphics"; graphics: Graphics }
  | { type: "set_project_graphics"; repo: string; graphics: Graphics | null }
  | { type: "set_project_keep_game_settings"; repo: string; value: boolean }
  | { type: "set_project_play_opens_own_launcher"; repo: string; value: boolean }
  | { type: "set_project_args"; repo: string; value: string | null }
  | { type: "set_project_branch"; repo: string; value: string | null }
  | { type: "set_project_switches"; repo: string; value: string | null }
  | { type: "apply_advice"; repo: string; id: string }
  | { type: "set_script_option"; repo: string; option: keyof ScriptOptions; enabled: boolean }
  | { type: "larp_settings"; repo: string }
  | { type: "set_larp_setting"; repo: string; key: string; value: string }
  | { type: "addons"; repo: string }
  | { type: "addon_set"; repo: string; id: string; on: boolean; confirmed?: boolean }
  | { type: "set_project_notes"; repo: string; notes: string }
  | { type: "save_preset"; repo: string; name: string; include_switches: boolean }
  | { type: "apply_preset"; repo: string; name: string | null }
  | { type: "delete_preset"; repo: string; name: string }
  | { type: "import_preset_file"; repo: string; path: string }
  | { type: "import_preset_text"; repo: string; text: string }
  | { type: "export_preset"; name: string; path: string }
  | { type: "preset_text"; name: string }
  | { type: "detected_preset"; repo: string }
  | { type: "choose_install_dir"; path: string }
  | { type: "use_default_install_dir" }
  | { type: "choose_cache_dir"; path: string }
  | { type: "use_default_cache_dir" }
  | { type: "choose_saves_dir"; path: string }
  | { type: "use_default_saves_dir" }
  | { type: "confirm_move"; answer: "move" | "keep" | "cancel" }
  | { type: "open"; what: "project_folder" | "backgrounds" | "workspace" | "update" | "cache" | "saves" | "mods" | "bindings" | "logs" | "agent_kit" | "dev_runs" | "harness" | "build_saves"; repo?: string }
  | { type: "export_log"; path: string; repo?: string }
  | { type: "check_update" }
  | { type: "download_update" }
  | { type: "restart_to_update" }
  /** Swaps the launcher's window for the update screen, which downloads the update and restarts. */
  | { type: "update_now" }
  /** Leaves the update screen for the launcher's window; a download goes on. */
  | { type: "leave_update" }
  | { type: "saves_list"; repo: string }
  | { type: "checkpoint"; name: string; source: string }
  | { type: "import_save_zip"; path: string }
  | { type: "save_wgs_scan"; repo: string; folder: string }
  | { type: "save_wgs_import"; repo: string; folder: string; names: string[]; at?: number }
  | { type: "save_transfer_scan"; repo: string; folder?: string }
  | { type: "save_transfer_import"; repo: string; path: string; at?: number }
  | { type: "save_slots"; repo: string }
  | { type: "save_rename"; repo: string; slot: string; name: string; at?: number }
  | { type: "save_picture"; repo: string; slot: string }
  | { type: "save_backups"; repo: string }
  | { type: "switch_guide"; repo: string }
  | { type: "save_restore"; repo: string; id: string; at?: number }
  | { type: "export_save"; source: string; path: string }
  | { type: "delete_save"; path: string }
  | { type: "accept_notice" }
  | { type: "storage_scan" }
  | { type: "clear_cache"; repo: string }
  | { type: "mod_add"; path: string }
  | { type: "mod_set_on"; entry: string; on: boolean }
  | { type: "mod_remove"; entry: string }
  | { type: "keystone" }
  | { type: "keystone_install" }
  | { type: "keystone_build"; repo: string; on: boolean }
  | { type: "keystone_mod"; id: string; on: boolean }
  | { type: "keystone_fix"; id: string }
  | { type: "keystone_log"; id?: string }
  | { type: "keystone_folder" }
  | { type: "mp" }
  | { type: "mp_install"; id: string }
  | { type: "mp_remove"; id: string }
  | { type: "mp_open"; id: string }
  | { type: "mp_build"; id: string; repo: string; on: boolean }
  | { type: "mp_server_install"; id: string }
  | { type: "mp_server"; id: string; on: boolean }
  | { type: "mp_log"; id: string; index: number }
  | { type: "mp_servers"; again?: boolean }
  /** Starts the Join sheet: checks, install/update when needed, then start (MpView.join follows it). */
  | { type: "mp_join"; project: string; address: string | null; server_name?: string | null }
  | { type: "mp_join_close" }
  | { type: "mp_setup_build"; repo: string }
  | { type: "mp_check"; again?: boolean }
  | { type: "mp_fix"; fix: MpFix }
  /** "Check my network": the STUN check, only when pressed. */
  | { type: "mp_net_check" }
  /** A scrubbed text of the Join sheet / checks for a bug report. */
  | { type: "mp_details" }
  /** The name other players see (2-24 letters, digits, space, - _ .); "" clears it (random each Join); refused if it matches the PC or Windows user name. */
  | { type: "mp_name"; name: string }
  | { type: "mp_streamer"; on: boolean }
  /** "What others can see" was read before the first public server. */
  | { type: "mp_public_ack" }
  /** Let a client do one privacy item again (on), or turn it back off (off). The window warns before `on`. */
  | { type: "mp_privacy_allow"; project: string; what: MpPrivacyItem["what"]; on: boolean }
  | { type: "reshade_check"; again?: boolean }
  | { type: "reshade_install"; repo: string }
  | { type: "reshade_set_on"; repo: string; on: boolean }
  | { type: "reshade_remove"; repo: string }
  | { type: "reshade_package"; repo: string; name: string; on: boolean }
  | { type: "reshade_look"; repo: string; look: ReshadeLook }
  | { type: "get_nvidia_files" }
  | { type: "set_fsr_dll"; path: string | null }
  | { type: "set_mac_runner"; runner: MacRunnerChoice }
  | { type: "clear_previous"; repo: string }
  | { type: "set_language"; language: string | null }
  | { type: "set_system_languages"; languages: string[] }
  | { type: "bench_share"; repo: string; at: number; log: boolean }
  | { type: "bench_save_log"; repo: string; at: number }
  | { type: "bench_community"; repo: string }
  | { type: "set_never_ask_share"; value: boolean }
  | { type: "set_discord_presence"; value: boolean }

export interface UpdateNotes {
  base: string
  head: string
  url: string
  total: number
  files: number
  partial: boolean
  category: "maintenance" | "other"
  commits: { sha: string; title: string; parent_count: number }[]
}

/** The Changes tab's versions of a project (src-tauri/src/versions.rs), read when the player asks. */
export interface ProjectVersions {
  /** "commits": built from source; "releases": installed from its GitHub release. */
  kind: "commits" | "releases"
  versions: {
    /** What `install_version` takes: `commit:<sha>`, `tag:<name>` or `release:<tag>`. */
    id: string
    commit: string | null
    tag: string | null
    /** The commit's first line or the release's name; empty when not known. */
    title: string
    date: string | null
    prerelease: boolean
  }[]
}

// --- Community benchmark (src-tauri/src/bench.rs, src-tauri/src/session_record.rs) ---

/** The share dialog's issue: the payload and the link (bench.rs `Share`). */
export interface BenchShare {
  title: string
  payload: string
  pretty: string
  url: string
  /** The link carries the payload; false: the form asks for the clipboard's. */
  in_link: boolean
  /** Whether this session's log can be saved to attach: only the newest session's is kept. */
  log_ready: boolean
}

export interface BenchBucket {
  build: string
  yours: boolean
  cfg: { rt: boolean | null; up: string | null; fg: boolean | null; run: string | null; os: string | null }
  gpu: string
  n: number
  pcs: number
  level: "none" | "early" | "full"
  fps: { med: number; iqr: [number, number]; p1: number; n: number } | null
  hours: number | null
  crashes_per_hour: number | null
  mem: { ram_med: number | null; ram_p90: number | null; vram_med: number | null; vram_p90: number | null; vram_limit_share: number | null } | null
  tel: { ttff_med: number | null; pcache_hit_med: number | null; prefused_share: number | null; devrm_per_hour: number | null; dips_per_hour_med: number | null } | null
  /** Known problems by share of contributors; null when the bucket has no numbers. */
  kp: Record<string, number> | null
}

/** "Players with a card like yours" for one project (bench.rs `CommunityView`). */
export interface CommunityView {
  status: "missing" | "ready"
  fetching: boolean
  generated: string | null
  threshold: { early: number; accounts: number; pcs: number }
  your_class: string | null
  matched: "model" | "tier" | null
  yours: number | null
  classes: { gpu: string; rows: BenchBucket[] }[]
}

/** A look: a ReShade preset the launcher writes (Ignition's values), or ReShade's own preset file. */
export type ReshadeLook = "none" | "sharp" | "vivid" | "cinematic" | "own"

/** One effect package from ReShade's own list (EffectPackages.ini). */
export interface ReshadePackage {
  name: string
  description: string
  /** Its GitHub page. */
  repository: string | null
  /** ReShade's setup always installs it. */
  required: boolean
  /** ReShade's setup ticks it to start with. */
  recommended: boolean
  installed: boolean
}

/** ReShade beside a build's program (src-tauri/src/reshade.rs). */
export interface ReshadeView {
  installed: boolean
  on: boolean
  version: string | null
  /** A dxgi.dll the launcher did not put there: left alone, so ReShade can't go in. */
  foreign: boolean
  /** Installed, but gone from the build's folder (an update replaced it): put back at the next Play. */
  missing: boolean
  look: ReshadeLook
  /** The effect packages installed, by name. */
  packages: string[]
  /** reshade.me's newest version, once looked up. */
  latest: string | null
  /** `latest` is newer than the version installed. */
  update: boolean
  checked: boolean
  /** A download runs for this build: what it says. */
  busy: string | null
  /** A download runs for another build. */
  waiting: boolean
  /** Why the last change failed. */
  error: string | null
  /** ReShade's list of effect packages (with which are installed here). */
  package_list: ReshadePackage[]
}

/** What actiVIty says about a build (src-tauri/src/activity_api.rs `BuildInfo`). */
export interface ActivityInfo {
  /** actiVIty's id for the build, for its feed (`buildActivityFeed`). */
  id: string
  author: string | null
  rank: number | null
  /** 0 to 100; null is "not enough measured data yet", never zero. */
  score: number | null
  score_delta: number | null
  confidence: "high" | "medium" | "low" | string | null
  /** How much of the score is measured, 0 to 1. */
  coverage: number | null
  /** actiVIty's own word for how far it is, such as "Playable" (shown as actiVIty writes it). */
  status: string | null
  /** The system it is for, as actiVIty writes it: compare with `snapshot.brand.platform`. */
  os: string | null
  /** The card the frame rate was measured on. */
  bench_gpu: string | null
  /** Measured on actiVIty's reference PC. */
  reference_rig: boolean
  /** Repository events (commits, releases, tags, forks) in the last 7 days. */
  events_7d: number | null
  /** UTC, RFC 3339. */
  last_event_at: string | null
  updated_at: string | null
}

/** One repository event of a build on actiVIty. */
export interface ActivityEvent {
  kind: "commit" | "release" | "tag" | "fork" | string
  title: string
  actor: string | null
  /** UTC, RFC 3339. */
  created_at: string
  time_is_estimate: boolean
  /** The commit or release on GitHub. */
  source_url: string | null
  /** The event's page on actiVIty. */
  url: string | null
}

/** A build's newest events (at most 10) and its activity page on actiVIty. */
export interface ActivityFeed {
  events: ActivityEvent[]
  url: string | null
}

/** A build of a listed project found in a folder on this PC (find_builds.rs `Found`). */
export interface FoundBuild {
  folder: string
  repo: string
  name: string
  /** By the checkout's git remote, or a guess from the folder's name. */
  how: "remote" | "name"
  /** A git checkout, linked in place; else a folder with a program that plays where it is. */
  checkout: boolean
  program: string | null
  skip: "installed" | "duplicate" | null
}

/** What became of one confirmed match (find_actions.rs `Adopted`). */
export interface AdoptedBuild {
  repo: string
  error: string | null
}
