// Keystone for the mock launcher (src-tauri/src/keystone.rs `view`).
// ?keystone=missing (the default: not installed) · installed (with mods) · problems (a mod set
// aside after a crash, a broken one, doctor's findings) · empty (installed, no mods) · old
// (0.2.0, older than the Mods tab asks for) · downloading · failed (its download). Belobug and AvatarManz
// run on larp in the mock: the larp-family builds the Mods tab lists.

import type { KeystoneMod, KeystoneView } from "@/lib/types"

/** The larp-family builds in the mock. */
const LARP = new Set(["Belobug/VIctory-Belobug-AMD", "avatarmanz/VIctory-7900XTX"])

const MODS: KeystoneMod[] = [
  { id: "modpapi.scripthook-vi", name: "ScriptHook VI", version: "0.4.0", state: "ok", problems: [] },
  { id: "dazacode.vi-menu", name: "VI Menu", version: "1.2.0", state: "ok", problems: [] },
  { id: "dazacode.spotify-radio", name: "Spotify Radio", version: "1.0.0", state: "ok", problems: [] },
  { id: "lumen.palmshift", name: "Palmshift", version: "0.1.1", state: "disabled", problems: [] },
]

const PROBLEMS: KeystoneMod[] = [
  MODS[0]!,
  { id: "dazacode.vi-menu", name: "VI Menu", version: "1.2.0", state: "set-aside", problems: ["set aside after the last start: access violation in its own code (`keystone fix dazacode.vi-menu` to try again)"] },
  { id: "someone.old-trainer", name: "Old Trainer", version: "0.3.0", state: "broken", problems: ["made for xbox-1.0.1.0 but this game is xbox-1.0.2.1"] },
  MODS[2]!,
]

/** What the player changed in this page's life: builds' switches, mods on or off, mods fixed. */
const changed = {
  builds: new Map<string, boolean>(),
  mods: new Map<string, KeystoneMod["state"]>(),
  installedAt: 0,
}

export function mockKeystone(param: string | null, platform: string, installed: { repo: string; name: string }[], gameDir: string): KeystoneView {
  const downloading = param === "downloading" || (changed.installedAt > 0 && Date.now() - changed.installedAt < 2500)
  const has = param !== null && !["missing", "downloading", "failed"].includes(param) ? true : changed.installedAt > 0 && !downloading
  const base = has ? (param === "empty" ? [] : param === "problems" ? PROBLEMS : MODS) : []
  const mods = base.map((m) => ({ ...m, state: changed.mods.get(m.id) ?? m.state, problems: changed.mods.get(m.id) === "ok" ? [] : m.problems }))
  return {
    available: platform === "windows",
    installed: has,
    managed: has,
    version: has ? (param === "old" ? "0.2.0" : "0.3.0") : null,
    outdated: param === "old",
    install: downloading ? { state: "downloading" } : param === "failed" ? { state: "failed", error: "Could not install Keystone: GitHub answered 503" } : { state: "idle" },
    game_folder: gameDir !== "",
    builds: installed.filter((b) => LARP.has(b.repo)).map((b) => ({ ...b, on: changed.builds.get(b.repo) ?? (has && b.repo === "Belobug/VIctory-Belobug-AMD") })),
    mods,
    findings:
      has && param === "problems"
        ? [
            { level: "error", what: "dazacode.vi-menu crashed the game at the last start and is set aside", fix: "keystone log dazacode.vi-menu, then keystone fix dazacode.vi-menu --yes once it is fixed" },
            { level: "warn", what: "someone.old-trainer is made for another game build", fix: "get a version made for xbox-1.0.2.1 from its author" },
          ]
        : [],
    error: null,
  }
}

export function mockKeystoneInstall() {
  changed.installedAt = Date.now()
}

export function mockKeystoneBuild(repo: string, on: boolean) {
  changed.builds.set(repo, on)
}

export function mockKeystoneMod(id: string, on: boolean) {
  changed.mods.set(id, on ? "ok" : "disabled")
}

export function mockKeystoneFix(id: string) {
  changed.mods.set(id, "ok")
}
