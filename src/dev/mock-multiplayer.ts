// The Multiplayer tab for the mock launcher (src-tauri/src/multiplayer.rs `view`), from the real
// catalog's projects (src-tauri/multiplayer/catalog.json).
// ?multiplayer=empty (the default: nothing installed) · installed (AmericasM with an update, Sawgrass,
// FasterMP's server downloaded) · hosting (as installed, two servers running, one of them in the
// server list as the player's own) · failed (Menyoo's download failed) · clash (as installed, with
// FasterMP and AmericasM both in Belobug's mods folder). The server browser (`mp_servers`) has
// made-up servers on documentation addresses (203.0.113.x); VI-MP's list fails to answer.
// The setup line's checks: offline (no internet, every list fails) · limit (GitHub limits
// downloads) · clash (Set aside fixes it). Join runs a scripted sheet, one step every 700 ms:
// VI-MP and AmericasM end joined, FasterMP waits for F8 in game, the rest wait in their own
// launcher; joinfail ends with the game closed on a version mismatch. In the mock Belobug runs on ReVIctory and AvatarManz on VIctory, so FasterMP,
// AmericasM, Menyoo, Kerosene and Sawgrass are "for your builds" and the rest are not.
// Install, Remove, the build switches and Start / Stop change the page until it reloads.
// Privacy: no name at first (each Join uses a random one; "DESKTOP-1234" is refused as the PC's name), "What
// others can see" before the first Join; Allow switches for VI-MP's Discord status and AmericasM's Steam
// status and bug uploads (joinfail then offers "Review privacy"); ?multiplayer=streamer is as installed with streamer mode on.

import type { MpAuto, MpCheck, MpFix, MpHow, MpJoin, MpKind, MpLog, MpNote, MpPrivacy, MpPrivacyItem, MpProject, MpServerEntry, MpServers, MpView } from "@/lib/types"

/** The mock's installed builds' runtimes. */
const RUNTIME: Record<string, string> = {
  "Belobug/VIctory-Belobug-AMD": "revictory",
  "avatarmanz/VIctory-7900XTX": "victory",
}

type Ports = { port: number; proto: "udp" | "tcp" }[]

interface Entry {
  id: string
  name: string
  team: string
  repo: string | null
  url?: string
  license: string
  kind: MpKind
  how: MpHow
  runtimes: string[]
  notes: MpNote[]
  servers_page: string | null
  latest: string | null
  /** Systems its server runs on, and its ports. */
  server: { on: string[]; ports: Ports } | null
  logs: { name: MpLog["name"]; path: string }[]
}

// FasterMP and GotTwoApples were Keystone clients; Keystone can't run larp-mod-api mods yet, so no
// project is one now (docs/MULTIPLAYER.md, "Rethink after the first build"): both are listed.
const CATALOG: Entry[] = [
  {
    id: "traidy2222.fastermp", name: "FasterMP", team: "traidy2222", repo: "traidy2222/FasterMP", license: "GPL-3.0-or-later", kind: "multiplayer", how: "listed",
    runtimes: ["cnf-larp", "vodka", "victory", "revictory"], notes: ["self-updates"], servers_page: "https://sixm-servers.vercel.app", latest: "p11.214",
    server: { on: ["windows", "linux"], ports: [{ port: 30120, proto: "udp" }] },
    logs: [{ name: "client", path: "%LOCALAPPDATA%\\larp\\logs\\sixm-host.log" }, { name: "client", path: "%LOCALAPPDATA%\\larp\\logs\\sixm-spawn.log" }],
  },
  {
    id: "vonsek.americasm", name: "AmericasM", team: "Vonsek", repo: "Vonsek/AmericasM", license: "AGPL-3.0-or-later", kind: "multiplayer", how: "launcher",
    runtimes: ["cnf-larp", "vodka", "victory"], notes: ["steam-presence"], servers_page: "https://americasm.tech/servers", latest: "v0.9.3",
    server: { on: ["windows", "linux"], ports: [{ port: 30120, proto: "udp" }, { port: 30122, proto: "tcp" }] },
    logs: [],
  },
  {
    id: "vi-mp.vi-mp", name: "VI-MP", team: "VI-MP", repo: "VI-MP/VI-MP", license: "GPL-3.0", kind: "multiplayer", how: "launcher",
    runtimes: ["cnf-larp", "vodka"], notes: [], servers_page: "https://masterlist.vimp.app/servers", latest: "v0.6.2",
    server: { on: ["windows", "linux"], ports: [{ port: 7788, proto: "udp" }, { port: 7788, proto: "tcp" }] },
    logs: [{ name: "launcher", path: "%APPDATA%\\ViMP\\mods-guard.log" }],
  },
  {
    id: "tideopl.gottwoapples", name: "GotTwoApples", team: "TideOPL", repo: "TideOPL/GotTwoApples", license: "GPL-3.0", kind: "multiplayer", how: "listed",
    runtimes: ["cnf-larp", "vodka"], notes: ["game-addresses"], servers_page: "https://servers.hykits.club", latest: "0.4.1", server: null,
    logs: [{ name: "client", path: "<game>\\mods\\tideopl.gottwoapples\\GotTwoApplesMP\\GotTwoApplesMP.log" }, { name: "client", path: "<game>\\mods\\tideopl.gottwoapples\\GotTwoApplesMP\\profile.log" }],
  },
  {
    id: "revivedmp.revived-mp", name: "ReVIved-MP", team: "ReVIvedMP", repo: "ReVIvedMP/ReVIved-MP", license: "AGPL-3.0", kind: "multiplayer", how: "launcher",
    runtimes: ["cnf-larp", "vodka"], notes: ["account", "source-lags"], servers_page: null, latest: "v1.2.0",
    server: { on: ["windows", "linux"], ports: [{ port: 7777, proto: "udp" }] },
    logs: [{ name: "client", path: "%APPDATA%\\ReVIved\\sessions" }],
  },
  {
    id: "joeplenty.menyoo-dx12", name: "Menyoo DX12 Online", team: "joeplenty", repo: "joeplenty/menyoo-dx12", license: "MIT", kind: "coop", how: "launcher",
    runtimes: ["*"], notes: ["firewall"], servers_page: null, latest: "v1.4.0",
    server: { on: ["linux"], ports: [{ port: 27025, proto: "udp" }] },
    logs: [],
  },
  {
    id: "vyksav.4playerscoop", name: "4PlayersCoop", team: "vyksav", repo: "vyksav/4PlayersCoop", license: "GPL-3.0", kind: "local-coop", how: "overlay",
    runtimes: ["vodka"], notes: ["exact-runtime"], servers_page: null, latest: "v0.3.0", server: null,
    logs: [{ name: "client", path: "<build>\\runtime\\logs" }],
  },
  {
    id: "leonidamp.leonidamp", name: "LeonidaMP", team: "LeonidaMP", repo: null, url: "https://leonidamp.org", license: "MIT", kind: "multiplayer", how: "listed",
    runtimes: ["cnf-larp", "vodka"], notes: ["preview", "account"], servers_page: "https://leonidamp.org", latest: null, server: null,
    logs: [{ name: "launcher", path: "%LOCALAPPDATA%\\LeonidaMP\\logs\\launcher.log" }],
  },
  {
    id: "satanas1275.kerosene-multiplayer", name: "Kerosene multiplayer", team: "Satanas1275", repo: "Satanas1275/Kerosene-multiplayer", license: "CC-BY-NC-SA-4.0", kind: "coop", how: "listed",
    runtimes: ["victory"], notes: ["needs-other-mod", "closed-relay", "noncommercial"], servers_page: null, latest: null, server: null, logs: [],
  },
  {
    id: "grass-mp.sawgrass", name: "Sawgrass", team: "grass-mp", repo: "grass-mp/sawgrass", license: "AGPL-3.0", kind: "multiplayer", how: "launcher",
    runtimes: ["victory"], notes: ["account", "closed-source", "preview"], servers_page: null, latest: "v0.2.0", server: null, logs: [],
  },
  {
    id: "altify-developing.altify-mp", name: "altify-mp", team: "Altify-Developing", repo: "Altify-Developing/altify-mp", license: "GPL-3.0", kind: "coop", how: "listed",
    runtimes: ["cnf-larp"], notes: ["needs-other-mod", "preview"], servers_page: null, latest: null, server: null, logs: [],
  },
]

/** What each client does with the player's data (the catalog's `privacy` blocks, worded as Rust words them). */
type Item = Omit<MpPrivacyItem, "can_allow" | "allowed"> & { can_allow?: boolean }
const PRIVACY: Record<string, Item[]> = {
  "vi-mp.vi-mp": [
    { what: "name", state: "set", line: "Your name: set by the launcher" },
    { what: "discord-presence", state: "off", line: "Discord status: off (set by the launcher)", can_allow: true },
  ],
  "vonsek.americasm": [
    { what: "steam-presence", state: "off", line: "Steam status: off (set by the launcher)", can_allow: true },
    { what: "bug-upload", state: "off", line: "Bug reports sent in the background: off (set by the launcher)", can_allow: true },
  ],
  "traidy2222.fastermp": [
    { what: "self-update", state: "on", line: "It downloads its own updates when it starts" },
    { what: "account", state: "own", line: "Its account and name are set in its own window" },
  ],
  "revivedmp.revived-mp": [
    { what: "account", state: "on", line: "It signs in with an account on its team's server" },
    { what: "name", state: "set", line: "Your name: set by the launcher (REVIVED_NAME)" },
  ],
  "joeplenty.menyoo-dx12": [{ what: "relay", state: "on", line: "Players meet through its team's relay server, which sees your address" }],
}

/** A project's privacy items, with the player's Allow switches (`id|what`). */
function privacyItems(id: string): MpPrivacyItem[] {
  return (PRIVACY[id] ?? []).map((i) => ({ ...i, can_allow: i.can_allow ?? false, allowed: state.allowed.has(`${id}|${i.what}`) }))
}

/** The PC's name in the mock: a name equal to it is refused. */
const PC_NAME = "DESKTOP-1234"

/** How long a mocked install, update, remove or server download takes. */
const JOB_MS = 2500

/** What the player did in this page's life. */
const state = {
  seeded: false,
  /** Installed clients and their versions. */
  installed: new Map<string, string>(),
  /** Downloaded servers. */
  servers: new Set<string>(),
  /** Running servers: when each started. */
  running: new Map<string, number>(),
  /** Keystone clients' build switches, `id|repo`. */
  builds: new Map<string, boolean>(),
  /** Jobs at work: what and since when. */
  jobs: new Map<string, { what: "install" | "update" | "remove" | "server"; at: number }>(),
  failed: new Map<string, string>(),
  clash: false,
  hosting: false,
  param: null as string | null,
  /** "Play online with": the chosen build. */
  build: null as string | null,
  /** When "Check again" was pressed (the checks run for a moment). */
  checkAt: 0,
  netChecked: false,
  /** Belobug's set-aside FasterMP (the clash fix). */
  setAside: false,
  firewall: false,
  join: null as { project: string; address: string | null; server_name: string | null; at: number } | null,
  privacy: { name: null, suggested: "Player-4821", streamer: false, public_ack: false } as MpPrivacy,
  /** Privacy items the player allowed, `id|what`. */
  allowed: new Set<string>(),
}

/** The chosen state, set up once: what is installed and running when the page opens. */
function seed(param: string | null) {
  if (state.seeded) return
  state.seeded = true
  state.param = param
  state.clash = param === "clash"
  state.hosting = param === "hosting"
  state.privacy.streamer = param === "streamer"
  if (param !== null && param !== "empty") {
    state.installed.set("vonsek.americasm", "v0.9.1")
    state.installed.set("grass-mp.sawgrass", "v0.2.0")
    state.servers.add("traidy2222.fastermp")
  }
  if (param === "hosting") {
    state.servers.add("vonsek.americasm")
    state.running.set("traidy2222.fastermp", Date.now() - 754_000)
    state.running.set("vonsek.americasm", Date.now() - 5_520_000)
  }
  if (param === "failed") state.failed.set("joeplenty.menyoo-dx12", "Could not download Menyoo-Online-v1.4.0-Windows-x64.zip: GitHub answered 503")
}

/** Ends the jobs whose time is up. */
function settle(now: number) {
  for (const [id, job] of state.jobs) {
    if (now - job.at < JOB_MS) continue
    state.jobs.delete(id)
    const e = CATALOG.find((p) => p.id === id)
    if (!e) continue
    if (job.what === "install" || job.what === "update") state.installed.set(id, e.latest ?? "")
    else if (job.what === "server") state.servers.add(id)
    else {
      state.installed.delete(id)
      state.servers.delete(id)
      state.running.delete(id)
      for (const key of state.builds.keys()) if (key.startsWith(`${id}|`)) state.builds.delete(key)
    }
  }
}

export function mockMultiplayer(param: string | null, platform: string, builds: { repo: string; name: string }[], gameDir: string, keystone: boolean): MpView {
  seed(param)
  const now = Date.now()
  settle(now)
  const projects: MpProject[] = CATALOG.map((e) => {
    const installed = state.installed.get(e.id) ?? null
    const job = state.jobs.get(e.id)
    const failed = state.failed.get(e.id)
    const mine = builds
      .filter((b) => RUNTIME[b.repo] && (e.runtimes.includes("*") || e.runtimes.includes(RUNTIME[b.repo]!)))
      .map((b) => ({ ...b, runtime: RUNTIME[b.repo]!, on: e.how === "keystone" && installed !== null && (state.builds.get(`${e.id}|${b.repo}`) ?? false) }))
    const server = e.server && e.server.on.includes(platform) ? e.server : null
    const logs: MpLog[] = e.logs.map((l, i) => ({
      name: l.name,
      path: l.path,
      exists: installed !== null && i === 0,
      modified: installed !== null && i === 0 ? Math.floor(now / 1000) - 7200 : null,
    }))
    if (server && state.servers.has(e.id)) {
      const started = state.running.get(e.id)
      // i18n-ignore: a path
      logs.push({ name: "server", path: `%LOCALAPPDATA%\\VILauncher\\logs\\mp-${e.id}-server.log`, exists: true, modified: Math.floor((started ?? now - 86_400_000) / 1000) })
    }
    return {
      id: e.id,
      name: e.name,
      team: e.team,
      repo: e.repo,
      url: e.url ?? `https://github.com/${e.repo}`,
      license: e.license,
      kind: e.kind,
      how: e.how,
      runtimes: e.runtimes,
      builds: mine,
      notes: e.notes,
      servers_page: e.servers_page,
      installed,
      latest: e.latest,
      update: installed !== null && e.latest !== null && installed !== e.latest,
      job: job ? { state: "working", what: job.what, done: Math.min(0.99, (now - job.at) / JOB_MS) } : failed ? { state: "failed", error: failed } : { state: "idle" },
      server: server && { installed: state.servers.has(e.id), version: state.servers.has(e.id) ? e.latest : null, running: state.running.has(e.id), ports: server.ports },
      logs,
      privacy: privacyItems(e.id),
      auto: AUTO[e.id] ?? "guided",
    }
  })
  const playable = builds.filter((b) => projects.some((p) => p.builds.some((x) => x.repo === b.repo)))
  if (state.build === null || !playable.some((b) => b.repo === state.build)) state.build = playable[0]?.repo ?? null
  return {
    privacy: { ...state.privacy },
    checked: "2026-12-18",
    game_folder: gameDir !== "",
    keystone,
    projects,
    hosting: projects
      .filter((p) => p.server?.running)
      .map((p) => ({ id: p.id, name: p.name, ports: p.server!.ports, up: Math.floor((now - state.running.get(p.id)!) / 1000) })),
    setup: { build: state.build, checks: checks(now, builds, projects), checked_at: Math.floor((state.checkAt || now - 30_000) / 1000) },
    join: joinView(now, projects),
    clashes: state.clash
      ? [
          ...(state.setAside ? [] : [{ repo: BELOBUG, name: "Belobug", projects: ["FasterMP", "AmericasM"] }]),
          { repo: "avatarmanz/VIctory-7900XTX", name: "AvatarManz", projects: ["AmericasM", "Sawgrass"] },
        ]
      : [],
  }
}

function entry(id: string): Entry {
  const e = CATALOG.find((p) => p.id === id)
  if (!e) throw new Error(`There is no multiplayer project ${id}.`)
  return e
}

function idle(id: string) {
  if (state.jobs.has(id)) throw new Error(`${entry(id).name} is busy.`)
}

export function mockMpInstall(id: string) {
  const e = entry(id)
  idle(id)
  if (e.how === "listed") throw new Error(`The launcher can't install ${e.name}.`)
  state.failed.delete(id)
  state.jobs.set(id, { what: state.installed.has(id) ? "update" : "install", at: Date.now() })
}

export function mockMpRemove(id: string) {
  idle(id)
  state.failed.delete(id)
  state.jobs.set(id, { what: "remove", at: Date.now() })
}

export function mockMpOpen(id: string) {
  if (!state.installed.has(id)) throw new Error(`Install ${entry(id).name} first.`)
}

export function mockMpBuild(id: string, repo: string, on: boolean) {
  if (!state.installed.has(id)) throw new Error(`Install ${entry(id).name} first.`)
  // One multiplayer client per build: turning one on turns the others off.
  if (on) for (const key of state.builds.keys()) if (key.endsWith(`|${repo}`)) state.builds.set(key, false)
  state.builds.set(`${id}|${repo}`, on)
}

export function mockMpServerInstall(id: string) {
  if (!entry(id).server) throw new Error(`${entry(id).name} has no server.`)
  idle(id)
  state.jobs.set(id, { what: "server", at: Date.now() })
}

export function mockMpServer(id: string, on: boolean) {
  if (!state.servers.has(id)) throw new Error(`Download ${entry(id).name}'s server first.`)
  if (on) state.running.set(id, Date.now())
  else state.running.delete(id)
}

export function mockMpLog(id: string, index: number) {
  if (index < 0) throw new Error(`${entry(id).name} has no log ${index}.`)
}

type Listed = Omit<MpServerEntry, "playable" | "mine" | "join_link">

/** The public lists' servers: made-up names, documentation addresses. */
const SERVERS: Listed[] = [
  { project: "traidy2222.fastermp", name: "Vice Beach Freeroam", description: "Relaxed freeroam on the beach strip. No griefing, voice chat on Discord.", address: "203.0.113.24:30120", players: 27, max_players: 32, version: "p11.214", tags: ["freeroam", "chill", "voice", "eu"], official: false, locked: false, website: "https://example.com/vicebeach" },
  { project: "traidy2222.fastermp", name: "FasterMP Official #1", description: "The team's own test server. Expect restarts when a new build lands.", address: "203.0.113.10:30120", players: 41, max_players: 64, version: "p11.214", tags: ["official", "testing"], official: true, locked: false, website: null },
  { project: "traidy2222.fastermp", name: "Leonida Racing League", description: "Weekly street races. Sign up on the website before race night.", address: "203.0.113.57:30120", players: 9, max_players: 24, version: "p11.200", tags: ["racing", "events", "na"], official: false, locked: true, website: "https://example.com/lrl" },
  { project: "traidy2222.fastermp", name: "Port Gellhorn Roleplay", description: null, address: "203.0.113.88:30121", players: 3, max_players: 48, version: "p11.214", tags: ["roleplay", "serious", "whitelist", "eu"], official: false, locked: true, website: null },
  { project: "vonsek.americasm", name: "AmericasM | Vice City Sandbox", description: "Sandbox with spawnable cars and boats. Resets every night.", address: "203.0.113.31:30120", players: 18, max_players: 40, version: "0.9.3", tags: ["sandbox", "vehicles"], official: true, locked: false, website: "https://example.com/americasm" },
  { project: "vonsek.americasm", name: "Keys Coastal Cruise", description: "Car meets on the Overseas Highway at sunset.", address: "203.0.113.45:30120", players: 6, max_players: 20, version: "0.9.3", tags: ["cars", "meets"], official: false, locked: false, website: null },
  { project: "vonsek.americasm", name: "Grassrivers Survival", description: "Hard mode: no respawns until the hour ends.", address: "203.0.113.46:30124", players: 0, max_players: 16, version: "0.9.1", tags: ["survival", "hardcore"], official: false, locked: true, website: null },
  { project: "vi-mp.vi-mp", name: "VI-MP Community Hub", description: "General freeroam.", address: "203.0.113.70:7788", players: 22, max_players: 50, version: "0.6.2", tags: ["freeroam"], official: true, locked: false, website: null },
  { project: "tideopl.gottwoapples", name: "Two Apples Deathmatch", description: "Team deathmatch rounds in Ambrosia, 10 minutes each.", address: "203.0.113.92:27015", players: 14, max_players: 16, version: "0.4.1", tags: ["deathmatch", "teams"], official: false, locked: false, website: null },
  { project: "tideopl.gottwoapples", name: "Mount Kalaga Off-road", description: null, address: "203.0.113.93:27015", players: 2, max_players: 12, version: "0.4.0", tags: ["offroad"], official: false, locked: false, website: null },
  { project: "leonidamp.leonidamp", name: "LeonidaMP Official", description: "Preview server run by the LeonidaMP team.", address: "203.0.113.120:39001", players: 33, max_players: 100, version: null, tags: [], official: true, locked: false, website: "https://leonidamp.org" },
  { project: "leonidamp.leonidamp", name: "Hamlet Heist Crew", description: "Co-op heist runs. Account needed to join.", address: "203.0.113.121:39001", players: 5, max_players: 8, version: null, tags: ["heists", "co-op"], official: false, locked: true, website: null },
]

/** The player's own FasterMP server, in the list while it runs (?multiplayer=hosting). */
const MINE: Listed = { project: "traidy2222.fastermp", name: "FasterMP server", description: null, address: "203.0.113.7:30120", players: 1, max_players: 32, version: "p11.214", tags: [], official: false, locked: false, website: null }

/** When the mock's lists were last read. */
let readAt = Math.floor(Date.now() / 1000) - 20

export function mockMpServers(param: string | null, platform: string, builds: { repo: string; name: string }[], again: boolean): MpServers {
  seed(param)
  if (again) readAt = Math.floor(Date.now() / 1000)
  const playable = new Set(CATALOG.filter((e) => builds.some((b) => RUNTIME[b.repo] && (e.runtimes.includes("*") || e.runtimes.includes(RUNTIME[b.repo]!)))).map((e) => e.id))
  const ids = ["traidy2222.fastermp", "vonsek.americasm", "vi-mp.vi-mp", "tideopl.gottwoapples", "leonidamp.leonidamp"]
  const failed = new Set(state.param === "offline" ? ids : ["vi-mp.vi-mp"])
  const listed = [...SERVERS, ...(state.running.has(MINE.project) ? [MINE] : [])].filter((s) => !failed.has(s.project))
  const lists = ids.map((id) => ({
    project: id,
    name: entry(id).name,
    ok: !failed.has(id),
    count: failed.has(id) ? 0 : listed.filter((s) => s.project === id).length,
    error: failed.has(id) ? "did not answer in 8 s" : null,
  }))
  void platform
  return {
    servers: listed.map((s) => ({
      ...s,
      // AmericasM and VI-MP have their own join links; the others copy the address.
      join_link: s.project === "vonsek.americasm" ? `americasm://connect/${s.address}` : s.project === "vi-mp.vi-mp" ? `vimp://connect/${s.address}` : null,
      playable: playable.has(s.project),
      mine: s === MINE,
    })),
    lists,
    read_at: readAt,
  }
}


/** How far the launcher drives each project. */
const AUTO: Record<string, MpAuto> = { "vi-mp.vi-mp": "full", "vonsek.americasm": "full", "traidy2222.fastermp": "until-game" }

const BELOBUG = "Belobug/VIctory-Belobug-AMD"

/** The setup line's checks for the chosen build, worded as the launcher words them. */
function checks(now: number, builds: { repo: string; name: string }[], projects: MpProject[]): MpCheck[] {
  const running = now - state.checkAt < 900
  const offline = state.param === "offline"
  const build = builds.find((b) => b.repo === state.build)
  const runs = projects.filter((p) => p.builds.some((b) => b.repo === state.build)).map((p) => p.name)
  const list: MpCheck[] = [
    offline
      ? { id: "internet", state: "bad", line: "No internet: github.com can't be reached from this PC.", fix: { kind: "network-settings" } }
      : { id: "internet", state: "ok", line: "Internet works.", fix: null },
    state.param === "limit"
      ? { id: "github-limit", state: "warn", line: "GitHub is limiting downloads from your network until 18:40. Installs wait until then.", fix: null }
      : { id: "github-limit", state: offline ? "skipped" : "ok", line: offline ? "GitHub can't be asked while offline." : "GitHub downloads are allowed.", fix: null },
    offline
      ? { id: "lists", state: "bad", line: "No server list answered.", fix: { kind: "retry" } }
      : { id: "lists", state: "ok", line: "4 of 5 server lists answered.", fix: null },
    build
      ? { id: "build", state: "ok", line: `${build.name} runs ${runs.join(", ")}.`, fix: null }
      : { id: "build", state: "bad", line: "Pick the build to play online with.", fix: { kind: "pick-build" } },
    state.clash && state.build === BELOBUG
      ? state.setAside
        ? { id: "clash", state: "ok", line: "FasterMP is set aside in Belobug; AmericasM is the only client there.", fix: { kind: "put-back", project: "traidy2222.fastermp", repo: BELOBUG } }
        : { id: "clash", state: "bad", line: "Belobug has FasterMP and AmericasM installed: they turn each other off.", fix: { kind: "set-aside", project: "traidy2222.fastermp", repo: BELOBUG } }
      : { id: "clash", state: "ok", line: "One multiplayer client at most in this build.", fix: null },
  ]
  if (state.hosting) {
    list.push({ id: "host-port", state: "ok", line: "UDP 30120 is free for your server.", fix: null })
    list.push(
      state.firewall
        ? { id: "host-firewall", state: "ok", line: "Windows Firewall lets the FasterMP server in on home networks only.", fix: null }
        : { id: "host-firewall", state: "warn", line: "Windows Firewall lets the FasterMP server in on public networks too: on public Wi-Fi, others there could reach it.", fix: { kind: "firewall", project: "traidy2222.fastermp" } },
    )
  }
  list.push(
    state.netChecked
      ? { id: "host-reachable", state: "ok", line: "Friends outside your home can reach you at 203.0.113.7 (your router keeps the port).", fix: null }
      : { id: "host-reachable", state: "skipped", line: "Whether friends outside your home can reach you: not checked yet.", fix: null },
  )
  return running ? list.map((c) => ({ ...c, state: "running" as const, fix: null })) : list
}

/** One Join step's tick. */
const STEP_MS = 700

function joinView(now: number, projects: MpProject[]): MpJoin | null {
  const j = state.join
  if (!j) return null
  const p = projects.find((x) => x.id === j.project)
  const name = p?.name ?? j.project
  const tick = Math.floor((now - j.at) / STEP_MS)
  const offline = state.param === "offline"
  const installed = p?.installed !== null
  const script: { id: MpCheck["id"]; ticks: number; running: string; done: string }[] = [
    { id: "internet", ticks: 1, running: "Checking the internet…", done: "Internet works." },
    { id: "build", ticks: 1, running: "Checking the build…", done: "Belobug runs " + name + "." },
    { id: "client", ticks: installed ? 1 : 3, running: installed ? `Checking ${name}…` : `Installing ${name} ${p?.latest ?? ""} into Belobug…`, done: `${name} ${p?.latest ?? ""} is in Belobug.` },
    { id: "server", ticks: 1, running: "Asking the server…", done: j.address ? `The server answers at ${j.address}.` : "No server picked: you choose one in game." },
  ]
  const steps: MpCheck[] = []
  let at = 0
  for (const s of script) {
    if (offline && s.id === "internet") {
      steps.push(tick < 1 ? { id: s.id, state: "running", line: s.running, fix: null } : { id: s.id, state: "bad", line: "No internet: github.com can't be reached from this PC.", fix: { kind: "network-settings" } })
      return { ...j, state: tick < 1 ? "working" : "failed", steps, hint: null, problem: null }
    }
    if (tick < at) break
    steps.push(tick < at + s.ticks ? { id: s.id, state: "running", line: s.running, fix: null } : { id: s.id, state: "ok", line: s.done, fix: null })
    at += s.ticks
  }
  if (tick < at + 1) return { ...j, state: "working", steps, hint: tick >= at ? "Starting the game…" : null, problem: null }
  if (state.param === "joinfail")
    return {
      ...j,
      state: "failed",
      // With privacy switches applied, the failed sheet offers to review them (never loosens them by itself).
      steps: privacyItems(j.project).some((i) => i.can_allow && !i.allowed)
        ? [...steps, { id: "client", state: "warn", line: "Privacy switches were on for this start.", fix: { kind: "review-privacy", project: j.project } }]
        : steps,
      hint: null,
      problem: { code: "version-mismatch", line: `[${name}] disconnected: the server runs ${p?.latest ?? "a newer version"}, this client is older`, log_index: 0 },
    }
  const auto = AUTO[j.project] ?? "guided"
  if (auto === "full") return { ...j, state: "done", steps, hint: `The game is open and ${name} joins the server by itself.`, problem: null }
  if (auto === "until-game") return { ...j, state: "waiting-game", steps, hint: "Press F8 in game and paste the address (copied).", problem: null }
  return { ...j, state: "waiting-game", steps, hint: `${name}'s own launcher is open: pick ${j.server_name ?? "a server"} there.`, problem: null }
}

export function mockMpJoinStart(project: string, address: string | null, serverName: string | null) {
  entry(project)
  state.join = { project, address, server_name: serverName, at: Date.now() }
}

/** The name other players see: 2-24 letters, digits, space, - _ .; not the PC's name. Empty: a new random name each Join. */
export function mockMpName(name: string) {
  const n = name.trim()
  if (n === "") {
    state.privacy.name = null
    return
  }
  if (n.length < 2 || n.length > 24) throw new Error("A name has 2 to 24 characters.")
  if (!/^[\p{L}\p{N} ._-]+$/u.test(n)) throw new Error("A name can have letters, digits, spaces and - _ . only.")
  const bare = (x: string) => x.toLowerCase().replace(/[\d\s._-]/g, "")
  if (n.toLowerCase() === PC_NAME.toLowerCase() || (bare(n) !== "" && bare(n) === bare(PC_NAME))) throw new Error("That is this PC's name. Pick another so other players can't find your PC by it.")
  state.privacy.name = n
}

export function mockMpStreamer(on: boolean) {
  state.privacy.streamer = on
}

export function mockMpPrivacyAllow(project: string, what: MpPrivacyItem["what"], on: boolean) {
  const item = privacyItems(project).find((i) => i.what === what)
  if (!item?.can_allow) throw new Error(`${entry(project).name} has no switch for that.`)
  if (on) state.allowed.add(`${project}|${what}`)
  else state.allowed.delete(`${project}|${what}`)
}

export function mockMpPublicAck() {
  state.privacy.public_ack = true
}

export function mockMpJoinClose() {
  state.join = null
}

export function mockMpSetupBuild(repo: string) {
  state.build = repo
  state.checkAt = Date.now()
}

export function mockMpCheck(again: boolean) {
  if (again) state.checkAt = Date.now()
}

export function mockMpNetCheck() {
  state.checkAt = Date.now()
  state.netChecked = true
}

export function mockMpFix(fix: MpFix) {
  switch (fix.kind) {
    case "set-aside":
      state.setAside = true
      break
    case "put-back":
      state.setAside = false
      break
    case "firewall":
      state.firewall = true
      break
    case "install":
      mockMpInstall(fix.project)
      break
    case "update":
      mockMpInstall(fix.project)
      break
    case "retry":
      if (state.param === "offline") throw new Error("Still no internet: github.com can't be reached from this PC.")
      state.checkAt = Date.now()
      break
    case "pick-build":
    case "network-settings":
    case "review-privacy":
      break
  }
}

export function mockMpDetails(): string {
  const j = state.join
  return [
    "VILauncher multiplayer details (mock)",
    `Project: ${j ? entry(j.project).name : "none"}`,
    // Streamer mode masks addresses in Copy details too.
    `Server: ${j?.address ? (state.privacy.streamer ? "•••" : j.address) : "none"}`,
    `Build: ${state.build ?? "none"}`,
    "Checks: internet ok, github-limit ok, lists 4/5, build ok, clash ok",
  ].join("\n")
}
