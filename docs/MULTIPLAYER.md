# Multiplayer tab

A fourth page, BUILDS · MODS · MULTIPLAYER · SETTINGS, that puts the community's GTA VI
multiplayer and co-op projects in one place: which ones work with the builds the player has,
installing and updating their clients, hosting their servers, and reading their logs. Mods go
through Keystone, the launcher's only mod path.

Survey of 2026-12-18 (25 repositories read through the GitHub API and LeonidaMP's forge; nothing
was downloaded or run). The catalog is `src-tauri/multiplayer/catalog.json`.

## Rethink after the first build (2026-12-19)

The scene is decentralised and moves weekly: three of the surveyed repos were renamed within the
month, release asset names change with versions, and every big project already ships its own
launcher that installs its client, sets the other clients aside and updates itself. Findings that
changed the plan:

- **FasterMP under Keystone needs its bridge, not a loader change** (corrected 2026-12-19). The
  first reading was that Keystone's loader must forward `larp_mod_main`. It need not: the
  `LARP_MODS_DIR` loader in larp and VODKA only calls `LoadLibraryW` and never looks up
  `larp_mod_main` (VODKA 0.7.0 `apps/larp/src/mods.rs`; the string is in no `vodka.exe` here).
  Only FasterMP's own larp runner (`LARP_MODS`, `LarpApi` in `apps/sixm-launcher/src/runners.rs`)
  calls it. On stock larp and VODKA, FasterMP ships `sixm_host.dll`, a `DllMain` bridge that
  starts a thread, provides the API and calls `sixm.dll`'s `larp_mod_main`
  (`mods/sixm-host/README.md`). So a Keystone package for FasterMP names `sixm_host.dll` as its
  entry, with `sixm/sixm.dll` beside it. GotTwoApples and ReVIved start from `DllMain` and run.
- **Two managers on one mods folder fight.** VI-MP's `mods-guard`, ReVIved's `mods-off` and
  FasterMP's duplicate repair each move other files. The launcher must not also write there.
- **So the launcher is a hub, not a second manager.** It finds the projects, gets each one's own
  launcher or installer from the author's release, opens it, joins servers through the project's
  own links, shows the documented logs, and warns when two clients sit in the same build's mods
  folder. Keystone clients come back once one is packaged (FasterMP through `sixm_host.dll`) and
  tested in game.
- **The catalog must fail soft.** An asset pattern that matches nothing gives "Open the release
  page", never an error. The catalog stays embedded for now; the VIPortLive feed can carry a newer
  copy later.

## Server browser

All five public lists answer JSON without a key (checked 2026-12-19):

| Project | List | Shape | Join from the launcher |
|---|---|---|---|
| VI-MP | `https://masterlist.vimp.app/servers` | `{servers:[{name, ip, port, players, max_players, version, verified, locked, official}]}` | `vimp://connect/<host>:<port>` (registered by VI-MP's installer) |
| FasterMP | `https://sixm-servers.vercel.app/api/servers` | `{servers:[{name, description, tags, address, port, players:[names], ...}], store}` | in game: F8, or `mod sixm connect <ip:port>`; launcher copies the address |
| GotTwoApples | `https://servers.hykits.club/v1/servers` | `{servers:[{server_id, name, players, max_players, mp_version, proto_version, address, uses_tunnel, last_seen}]}` | in game browser or address; launcher copies it |
| AmericasM | `https://americasm.tech/v1/servers` | `[{server_id, name, endpoint, players, max_players, tags, whitelisted, description, website, join_url, ...}]` | `americasm://connect/<host>:<port>` (its `join_url`) |
| LeonidaMP | `https://leonidamp.org/leonidamp/v1/servers` | `{default, servers:[{address, name, players, maxPlayers, official, online, ...}], staleAfterSeconds}` | its own launcher; launcher copies the address |

ReVIved finds servers by broadcast and relay inside its launcher, and Menyoo uses fixed relay IPs:
no list to read.

Rules for the browser:

- Read in Rust (one thread per list, 8 s timeout, at most 2 MB and 1000 servers per list), cached
  60 s; Refresh asks again. A list that fails shows one quiet line, the others still show.
- **No player names.** FasterMP's list carries every player's name; the launcher keeps the count
  only and never stores or shows names.
- Text from the lists is shown as plain text, trimmed (name 80, description 200 characters).
  Links only when `https://`. Host and port are checked (`[A-Za-z0-9.-]` or IPv4/IPv6, port
  1-65535) before any `vimp://` / `americasm://` link is built.
- One list, sorted by players; filters: project, "Playable with my builds" (the project runs on a
  build the player has), search. Each row: name, project, players `12/32`, version, official mark
  as plain text. Join: the project's link when it has one, else Copy address with one line of how
  to join in that client.
- Hosting from the launcher marks the player's own server in the list when its address matches.

## Play online: pick a build, the launcher does the rest

The goal (user, 2026-12-19): not a pile of mods, but "pick a build and it does the magic": it
gets what is missing, checks what can go wrong, and says in plain words what failed and what to do.

### How far each project can be driven (read from their source, 2026-12-19)

| Project | Install for a build | Start on a server | What it tells us |
|---|---|---|---|
| VI-MP | `vimp install --larp <build>` | `vimp play <host:port> --larp <build> --name <n>` | `vimp status --larp <build> --json`, `vimp info <host:port> --json` (asks the server itself), `vimp update --to <version>` to match a server |
| AmericasM | `AmericasM-Setup.exe --target <build> --update` | `--target <build> --connect-uri americasm://connect/<host:port>` | `--check-update`, `nat-check`, a redacted diagnostics bundle |
| FasterMP | `launcher.bat --runner <exe> --install-only` | `launcher.bat --runner <exe>` starts the game; joining is in game (F8 / `mod sixm connect`) | `--check`, logs in `%LOCALAPPDATA%\larp\logs` |
| ReVIved-MP | its launcher (account) | its launcher | `revived-lan-status.json` and `revived-lan-client.log` in the build's mods |
| GotTwoApples, LeonidaMP, Menyoo, Sawgrass | their installer / launcher | in game or their launcher | their logs |

Three levels, said honestly in the window: **Automatic** (VI-MP, AmericasM), **Automatic until the
game opens** (FasterMP: the address is copied and the window says "press F8, paste"), **Guided**
(the rest: their launcher opens, the window shows what to pick).

### The setup line

At the top of the Multiplayer page: "Play online with [build ▾]" (the player's installed builds,
remembered) and one status line from the checks: "Ready" or the first problem with its Fix. A
chevron opens the checks page with every check.

### Checks

Each check is `ok`, `warn`, `bad`, `running` or `skipped`, with one translated line and at most one
Fix. Run when the page opens (cheap ones), before every Join, and on "Check again".

| Check | How | Fix |
|---|---|---|
| Internet | DNS for github.com and each list host; HTTPS to api.github.com (through the launcher's proxy settings). Tells apart: offline, DNS failing, HTTPS blocked (antivirus/proxy), slow (> 3 s) | Check again; open Windows network settings |
| GitHub limit | the `x-ratelimit-remaining` header of that call; 0 → downloads wait until the reset time | wait (shows the time) |
| Server lists | each list's own result (timeout, HTTP code, not JSON, empty) | Check again; the others still work |
| Build | the chosen build is installed and its runtime is one the project runs on; exact version where a project needs one (4PlayersCoop: VODKA 0.7.3) | pick another build; update the build |
| Client | the project's launcher/installer is downloaded; the client is in that build (VI-MP `status --json`, FasterMP `--check`) | Install / Install into this build |
| Client version | server's version from the list (VI-MP `version`, GotTwoApples `mp_version`) vs the installed client | VI-MP: `update --to <version>`; others: Update |
| Clashes | another project's client files in this build's mods folder | Set the other aside (moved to `<mods>\.vilauncher-off\<project>\`, with Put back), only on the player's press |
| Server | VI-MP: `vimp info --json`; AmericasM: HTTP status card on its game port; others: the list's last-seen age and DNS. We never send our own packets to someone else's game port. | none: says "not answering" / "listed 2 min ago" |
| Hosting: port | the port is free on this PC (bind test) | stop what uses it (names the process when the OS tells) |
| Hosting: firewall (Windows) | a rule for the server program exists | Add rule (one UAC prompt, `netsh advfirewall`) |
| Hosting: reachable | on "Check my network" only: one STUN request (RFC 5389) to a public STUN server gives the public address and whether the NAT keeps the port; says "friends outside your home can join" or "forward UDP <port> on your router" | none (explains port forwarding) |

### Join

Join on a server opens a small sheet that runs the steps live (the checks for that server, then
Install / Update when needed, then start), each step a line with its state. A failed step stops
there with its reason, its Fix and "Copy details" (a scrubbed text for a bug report: versions,
check results, the last 40 log lines, no names or home paths).

### After the game closes

The client's log is read (last 2000 lines, as job_log does) and matched against
`src-tauri/multiplayer/problems.json`: per project, a regex and a code. Codes the window words:
`version-mismatch`, `server-full`, `timed-out`, `refused`, `banned`, `wrong-password`,
`needs-account`, `game-version`, `client-crashed`. Patterns come from the clients' own error
strings in their source, never guessed. Unknown failure: "The game closed. Its log says: <last
error line>" with Open log.

## Rules

- **We host nothing.** Every file comes from its author's own release page, checked against the
  author's published SHA-256 list when there is one. No mirrors under dazacode.
- **Opt-in, off by default.** Nothing installs or starts until the player presses a button, and
  a project's notes (account needed, closed source, untested) show before Install.
- **One client at a time.** Every multiplayer client in the catalog conflicts with every other
  (several of them already set the others aside), so turning one on turns the rest off.
- **Keystone for the game side.** A client that is a plain mod DLL is unpacked into
  `<game>\mods\<id>\` with a `mod.json` (`kind: plugin`, `framework: native`), so Keystone
  checks it, loads it, logs it and sets it aside when it crashes the game. Clients that only work
  through their own launcher get that launcher, unchanged.
- **Honest labels.** "Works with" is what the project says, not what we tested. Each entry
  carries the notes the survey found.

## What is in the catalog

| Project | Kind | Runs on | Client in the launcher | Server |
|---|---|---|---|---|
| FasterMP (ex SixM, traidy2222/FasterMP) | multiplayer | larp forks, VODKA, VIctory forks, ReVIctory | Keystone mod (`sixm.dll`, `sixm_host.dll`) | `sixm-server`, UDP 30120, Windows + Linux |
| AmericasM (Vonsek/AmericasM) | multiplayer | larp, VODKA, VIctory forks | its setup program | `americasm-server`, UDP 30120 + TCP 30122 |
| VI-MP (VI-MP/VI-MP) | multiplayer | larp, VODKA | its launcher (`vimp.exe`) | `vimp-server` from the client's own zip (`"from": "client"`), 7788 UDP+TCP, Windows |
| GotTwoApples (TideOPL/GotTwoApples) | multiplayer | larp, VODKA | Keystone mod (`GotTwoApplesMP.dll` + its folder) | source only (Docker) |
| ReVIved-MP (ReVIvedMP/ReVIved-MP) | multiplayer | larp, VODKA | its launcher; account needed | `revived-server`, UDP 7777 |
| LeonidaMP (leonidamp.org) | multiplayer, preview | larp (NVIDIA), VODKA 0.7.6 | its launcher; account for some servers | `leonida-mp-server`, UDP 39001 |
| Menyoo DX12 Online (joeplenty/menyoo-dx12) | trainer + co-op | any DX12 runner | its installer | `menyoo-server`, UDP 27025, Linux |
| 4PlayersCoop (vyksav/4PlayersCoop) | local co-op, 2-4 on one PC | VODKA 0.7.3 only | overlay in the VODKA folder, own `Play-Coop.cmd` | none |
| Kerosene multiplayer (Satanas1275) | lobby co-op addon | VIctory + Kerosene | listed, not installed (needs Kerosene and Wine-style setup) | relay, closed |
| Sawgrass (grass-mp/sawgrass) | multiplayer, early | VIctory | its launcher; Telegram sign-in; closed client | closed |
| altify-mp (Altify-Developing) | P2P co-op plugin | worldsmith trainer on larp | listed, not installed (needs worldsmith) | none (a player hosts) |

Left out, and why:

- **TeamViceM/ViceM-Project**: a launcher window on a mock backend; no multiplayer yet. The org
  also re-uploads other teams' projects.
- **successorfx/sfx**: a fork of FiveM (Cfx.re, owned by Take-Two) under the CitizenFX licence,
  with its playable build only on its own site. Highest takedown and licence risk.
- **elaaabozak VI-MP / VIMP**: private testing, partial source, no release. **VI-Engine** is a
  runtime, not multiplayer (it can go in the Builds list on its own).
- **Gone**: Geckomacabre/vimp (404), DerpyLeader/SixM (404), SixM-labs/SixM (archived:
  "Rockstar does not allow it").
- **Too early**: the small repos from search (twinport, Friendzone, luzlink, NextGenM, SenchMP,
  the 0-1 star ones). They can be added to the catalog later without code changes.

## The page

Flat, as Settings and Mods are (docs/DESIGN.md): `max-w-[860px] px-12`, groups `space-y-10`.

1. **Header**: "Multiplayer" and one line: what it is, that the projects are made by their own
   teams, and that the player plays at their own risk.
2. **For your builds**: the projects that run on a build the player has installed. One row each:
   avatar, name, second line `Multiplayer · FasterMP p11.200 · installed` (or `Works with
   VODKA`), right side the action (Install / Update / Open) and a chevron into its page.
3. **Other projects**: the rest, collapsed behind "Show N".
4. **Hosting**: one line per server the player has started, with Stop.

A project's page (drill-in, Back to return):

- Name, team, licence, Source link; the notes ("Needs an account at …", "Closed source",
  "Untested in game") as plain lines, not pills.
- **Play**: for a Keystone client, a switch per compatible build ("Load FasterMP when I play
  VODKA"), then the normal Play. For a launcher client, Open. For the overlay, Play co-op.
- **Server**: Download server, Start / Stop, its port and protocol, "players join at
  `<your address>:30120`", and a note on opening the port. Where the project has none, the line
  says so. A server with `"from": "client"` in the catalog (VI-MP: stable releases ship
  `vimp-server.exe` and `server\server.cfg` in the client zip; only betas have a server zip,
  which would not match a stable client) has no download of its own: it is there once the
  client is installed ("Install VI-MP first." before), and runs from the client's folder, so
  `--cfg server/server.cfg` resolves there.

From a terminal, `VILauncher cli mp ...` drives the same backend: `mp`, `mp servers`, `mp checks`
and `mp join <project> <host:port> --dry-run` only read; `mp build`, `mp install`, `mp host` and
`mp join` need `--yes` and the gate `fix` has (agent access on, no launcher window). `mp host`
stays in the foreground and stops the server after `--minutes` (60), when it exits, or on Ctrl-C
or a closing terminal. The game `mp join` starts is detached from the terminal and keeps running
when the command line ends.
- **Logs**: each file the project documents (client, launcher, server), with whether it exists
  and when it changed; Open shows it. The launcher's own job log for installs is there too.
- **Remove**: takes out the client (Keystone `disable` then the folder) and the server files.

## Pieces

- `src-tauri/multiplayer/catalog.json`: the projects (repo, kind, runtimes, client and server
  release assets as patterns, files, ports, log paths, notes). Embedded with `include_str!`; a
  `multiplayer` field in the VIPortLive feed may replace it later without a launcher release.
- `src-tauri/src/multiplayer.rs`: catalog parsing, matching to the player's builds, downloads
  (reusing `release::latest` / `release::download` and the SHA-256 check from keystone.rs),
  client install into Keystone's mods folder or `<workspace>\multiplayer\<id>\`, server
  start/stop with output in `<workspace>\logs\mp-<id>-server.log`, log discovery.
- `src-tauri/src/launcher/multiplayer_actions.rs`: the window's actions.
- `src/features/multiplayer/`: the page and a project's page; `src/dev/mock-multiplayer.ts` for
  the browser preview (`?multiplayer=empty|installed|hosting|failed`).
- `scripts/vilauncher-agent.mjs`: `mp` (list) and `mp-log <id>`, read-only.

## Later

1. **One server browser.** Read each project's public list (FasterMP's sixm-servers.vercel.app,
   VI-MP's masterlist.vimp.app, GotTwoApples' servers.hykits.club, LeonidaMP's
   leonidamp.org/leonidamp/v1/servers, AmericasM's) into one list with name, players and ping,
   and Join hands the address to the right client. Needs each list's format checked first.
2. **Join links**: `americasm://connect/…`, invite codes, `connect <code>`.
3. **Keystone**: a `keystone install <zip> --manifest <mod.json>` command so the launcher stops
   writing mod.json itself, and the multiplayer clients' manifests published to a catalog for
   other launchers.
4. Ask the projects' teams to publish a `mod.json` with their releases.

## Privacy and streamer mode

Asked for on 2026-12-19 ("make sure people are safe on whatever the project's maker put in").
Safe by default; the player can only make it less private by choice, never by accident.

- **Name.** The player may pick a name to join as. Left empty, every Join uses a new random
  name (`Player-4821`), so sessions can't be linked. The launcher refuses a name equal to the PC
  name or the Windows user name (compared case-insensitively, also with digits and separators
  stripped) and never passes either. Clients that take a name from the launcher get it (VI-MP
  `--name`, ReVIved `REVIVED_NAME`, others per the catalog); clients that keep their own name
  field are marked `own` and the Join sheet says where to set it.
- **Turned off before each start, where the client allows it** (its own config file, flag or
  variable, never by patching its files): Discord presence, Steam presence, background bug and
  crash uploads, telemetry. What can't be turned off is listed as `on`, plainly, on the project
  page and before Install.
- **Streamer mode** (Settings and the Multiplayer page): server addresses, the player's own
  address from the network check, build and game folders, and log paths are replaced by
  `•••` on screen; Copy details masks them too. Copy address still copies the real address.
- **The player can loosen it, per project and per item, with a warning.** Some launchers or servers
  may refuse to work with a switch off (a server that needs a signed-in account, a client that
  won't start without its presence library). The project page's Privacy group has an "Allow"
  switch for each item the launcher turns off; turning one on shows what it means first, and it
  can be turned off again. When a Join fails for a project with switches applied, the failed sheet
  offers "Review privacy for <project>" (fix `review-privacy`): the launcher never loosens
  anything by itself. The name rule (never the PC or Windows user name) can't be loosened.
- **Before the first public server:** one sheet, "What others can see": your name, your network
  address (the server and, with peer-to-peer projects, other players), your voice if the server
  has voice chat and you turn it on, and what that project itself sends (its privacy items).
- The research table (per project: what leaves the PC and the switch for it) lives in
  `src-tauri/multiplayer/catalog.json` as each project's `privacy` block, built from their source.

### What each client does, and the switch (read from source, 2026-12-18)

Read from each project's source (shallow clones; LeonidaMP through its forge API; Sawgrass ships
a closed DLL, so only its docs). Paths are in that project's repository. **Applied** = the
launcher sets it before every Join (catalog `privacy` block, `multiplayer/privacy.rs`), unless
the player allowed that item for the project. "unknown": not found in the source.

| Project | Thing | Default | Switch | Applied | Evidence |
|---|---|---|---|---|---|
| VI-MP | name | `config name`, else **the PC name** (`COMPUTERNAME`) | `vimp play --name <n>`; `vimp config name <n>` (its own window) | yes, both | `cli/src/main.rs:90,890`; `client/vimp.ini.example:5` |
| VI-MP | Discord presence | on, while vimp's own window is open | `vimp config discord off` (`on`/`private`/`off`) | yes | `cli/src/discord.rs:18,148-165`; `cli/src/window.rs:2779-2780` |
| VI-MP | log upload to servers that keep logs | on (`log_upload=1`, `log_upload_previous=1`) | `vimp play --vimp log_upload=0 --vimp log_upload_previous=0` (`--vimp k=v` becomes `VIMP_K`) | yes, on `play` (not when only its window opens) | `client/logup.h:1-8`; `client/vimp.cpp:1081,1085`; `cli/src/main.rs:931-936` |
| VI-MP | self-update | `auto_update` auto, `update_channel` stable | `vimp config auto_update off` | no (kept on) | `cli/src/main.rs:13,77` |
| VI-MP | voice | on, only on servers with voice resources | `voice=0` in vimp.ini | no (player's choice) | `client/vimp.ini.example:660-663`; `client/vimp.cpp:885` |
| VI-MP | telemetry, accounts, relay | none found | - | - | unknown |
| AmericasM | name | `nickname` in `multiplayer.ini`, default `Player` | env `AMERICASM_NICKNAME` (`AMERICASM_NICK`, `CTA_NICKNAME`) | yes | `crates/americasm-proto/src/config.rs:33,151`; `crates/americasm-client-asi/src/runtime.rs:4428-4432` |
| AmericasM | Discord presence | on | env `AMERICASM_DISCORD_PRESENCE=0` | yes | `crates/americasm-client-asi/src/runtime.rs:13577-13583` |
| AmericasM | Steam presence (app 215, Source SDK Base 2006) and Steam login ticket to servers that ask | on when Steam runs | env `AMERICASM_STEAM_PRESENCE=0` (also stops the ticket) | yes | `crates/americasm-client-asi/src/steam_presence.rs:1-32`; `steam_identity.rs:1-8` |
| AmericasM | anonymous bug reports + session counts | asks once (`consent=ask`) | `consent=no` in `%LOCALAPPDATA%\AmericasM\AmericasM.app\bug-reports.txt` | yes, when that folder exists | `apps/americasm-installer/src/bug_report.rs:1-26,42,127-131`; `session_health.rs:12-16` |
| AmericasM | "Report a bug" outbox (`--send-bug-reports`) | only on the player's press | - | no (player's press) | `apps/americasm-installer/src/bug_report.rs:20-25` |
| AmericasM | Discord user id to servers that ask | on when Discord runs | none found | no | `crates/americasm-client-asi/src/player_identity.rs:1-11`; `discord_identity.rs:1-5` |
| AmericasM | self-update | stable channel | env `AMERICASM_UPDATE_CHANNEL` (channel only) | no | `apps/americasm-installer/src/updater.rs:152-155` |
| AmericasM | STUN | only `nat-check` | - | no | `apps/americasm-installer/src/nat_probe.rs:1-8` |
| AmericasM | voice | on | env `AMERICASM_VOICE` | no (player's choice) | `crates/americasm-client-asi/src/runtime.rs:3836-3839` |
| FasterMP | name | `name.txt` in its data folder, default `player` | write `%LOCALAPPDATA%\larp\mods-data\sixm\name.txt` | yes | `mods/sixm/src/net.rs:313-331`; `docs/players/troubleshooting.md:184` |
| FasterMP | Discord presence | on | `discord.txt` = `off` (same folder), or `mod sixm discord off` | yes | `mods/sixm/src/discord.rs:14,158-171,198-201`; `docs/players/privacy.md` "Discord" |
| FasterMP | crash receipts / crash place / flight uploads | on | marker `%LOCALAPPDATA%\larp\logs\.sixm-reports-off` (= `reports off`) | yes | `mods/sixm/src/crash.rs:6-12,18-38`; `mods/sixm/src/lib.rs:920-928` |
| FasterMP | statistics to the server | on | none (`reports off` does not stop them) | no | `docs/players/privacy.md:44-50` (`mods/sixm/src/stats.rs`) |
| FasterMP | Fluxer sign-in (pass kept 30 days) | off until the player signs in | - | own | `mods/sixm/src/fluxer.rs:1-9` |
| FasterMP | self-update | on | `no-update.txt` in its data folder | no (kept on) | `mods/sixm/src/update.rs:121-130` |
| FasterMP | voice, address | on (voice on voice servers) | F9 `voice off` | no | `docs/players/privacy.md` "Playing on a server" |
| FasterMP | data folder of runners with their own root (Neo) | - | - | the launcher writes the default folder only | `apps/sixm-launcher/src/main.rs:863` |
| ReVIved-MP | name | its launcher's `name` (empty), client default `player` | `name = "<n>"` in `%APPDATA%\ReVIved\launcher.toml`; env `REVIVED_NAME` | yes, both | `launcher/src/config.rs:1,21,56`; `launcher/src/join.rs:94`; `client/src/core/config.rs:53,172` |
| ReVIved-MP | self-update | checks on start, installs only on press | `update_check = false` (launcher.toml) | no | `launcher/src/config.rs:46-48,70-72` |
| ReVIved-MP | accounts (`accounts.revive.mp`), Discord presence, telemetry | not found (Discord is only an invite link) | - | - | unknown; `launcher/src/gui3.rs:13` |
| GotTwoApples | name | `player_name` in `mp.ini`, default `Player` | `[mp] player_name` in `<build>\GotTwoApplesMP\mp.ini` | yes, when that folder exists | `mp/src/config.rs:34,298,392`; `mp/src/paths.rs:47-48` |
| GotTwoApples | Cloudflare tunnel (`cloudflared`) for hosts | on (`use_tunnel = true`, hides the host's address) | `use_tunnel` | no (it protects the host) | `mp/src/config.rs:254-255,314`; `CHANGELOG.md:73` |
| GotTwoApples | master heartbeat | only when hosting with `public = true` | `public` | no | `mp/src/master.rs:16-21`; `mp/src/config.rs:253,313` |
| GotTwoApples | telemetry, Discord, updates | none found | - | - | unknown |
| Menyoo DX12 | name | `[coop] player_name` in `menyooStuff\menyooConfig.ini`, default `Player` | that key | own (folder not certain) | `src/config.rs:2036,2949-2956` |
| Menyoo DX12 | official relays (fixed addresses) and their STUN | on (`coop_relay_region = auto`) | `coop_relay_region = lan` | no (breaks online) | `src/coop.rs:143-146`; `src/config.rs:3056-3071` |
| Menyoo DX12 | server accounts (`/register`, `/login`) | per server | - | own | `CHANGELOG.md:109` |
| Menyoo DX12 | self-update | launcher's `auto_check_updates` | that setting | no | `crates/menyoo-launcher/src/app.rs:204` |
| LeonidaMP | name | **the Windows user name** (`USERNAME`), written as `name=` in `eagle-eye-mp.cfg` | its launcher's profile name | own (it is not installed by us; change it there) | `launcher/src-tauri/src/lib.rs:1022-1026,3484` |
| LeonidaMP | accounts (local, linked to its server) | sign-in in its launcher | - | own | `launcher/src-tauri/src/accounts.rs:1-10`; `lib.rs:1185-1200` |
| LeonidaMP | anonymous reports | off; manual or opt-in on failed launches | - | - | `launcher/src-tauri/src/diagnostics.rs:1-6`; `docs/DIAGNOSTICS.md:48-55` |
| LeonidaMP | self-update | manifest from leonidamp.org | - | no | `launcher/src-tauri/src/launcher_update.rs:1-7` |
| LeonidaMP | voice | on (`voice_enabled = true`) | its settings menu | no | `mod/eagle-eye-settings.hpp:321` |
| Sawgrass | name | asked at connect (client is a closed DLL) | - | own | `docs/architecture.md:126-128` |
| Sawgrass | accounts, updates | planned (launcher with auto-update) | - | unknown | `docs/roadmap.md:28,130` |
| 4PlayersCoop, Kerosene, altify-mp | everything | not read | - | - | unknown |

### Hosting is private by default

Checked in each server's source before the launcher starts it (2026-12-19):

| Server | Its default | What the launcher starts it with |
|---|---|---|
| VI-MP | Not on the public list (`sv_master 0`, server.cfg.example:24-26); binds 0.0.0.0 | `set sv_master 0` set in `server/server.cfg` before each start |
| AmericasM | The code says `ServerVisibility::Private` (apps/americasm-server/src/config.rs:64-69), **but the `server.cfg` its download ships says `visibility public`**: the first hosting test listed it on americasm.tech (address hidden by `sv_privacy`, join link public) | `--config server.cfg` and `visibility private` set in it before each start; checked live: no join link, no heartbeat |
| FasterMP | `who = "home"` in its template, but **`open_port = true`: asks the router to open the port by UPnP** (apps/sixm-server/server.toml:11-14, main.rs:97-99) | `--who home --no-open-port`: this PC and home network only, no router change (the flags win over the `open_port = true` its `init` writes). Its own `sixm-server init` runs before each start, as its Docker image does: server.toml, admins.txt and its default resources (chat, voice, cars, moderation; `bug` and `crash` keep reports on the server, nothing uploaded) |

Each server's `private` lines (catalog.json) are set in its own config before every start, so a
setting the server writes back (or a new release's default) can't make it public.
Making a server reachable from the internet (a public list, a router port, an invite code) stays the
host's own choice, in the server's own settings.

### Windows Firewall

Windows' own "Allow access" prompt, shown the first time a server opens its port, makes allow
rules for **public networks** too (seen on 2026-12-19 for all three servers: `VI:MP dedicated
server`, `sixm-server`, `americasm-server`, Allow, Public). The hosting check reads every enabled
inbound allow rule naming the server program (PowerShell's firewall objects, not `netsh`, whose
labels are in the Windows language) and the category of the networks the PC is on:

| What Windows has | The check | Fix |
|---|---|---|
| An allow rule for public networks | warn: on public Wi-Fi others could reach it | `firewall` |
| No allow rule | warn: players at home may not reach it | `firewall` |
| Home only, but every network is set to Public | warn: set the network to Private | `network-settings` |
| Home only | ok | none |

The `firewall` fix (one administrator prompt) sets that program's inbound allow rules to Private
and adds `VILauncher <project> server` (Allow, Private) when it is missing. Joining a server on the
same PC is not affected. Tested on Windows 11 for VI-MP, FasterMP and AmericasM
(`VILauncher cli mp firewall <id> --yes`, then `mp checks`).

