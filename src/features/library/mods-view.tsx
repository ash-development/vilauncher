import { useCallback, useEffect, useRef, useState } from "react"
import { AlertTriangle, Download, FileText, FolderOpen } from "lucide-react"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { FlatGroups, Group, Row } from "@/components/ui/group"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { act } from "@/lib/api"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { KeystoneBuild, KeystoneMod, KeystoneView } from "@/lib/types"
import { cn } from "@/lib/utils"

/** The page's column, as wide as the Settings page's. */
const COLUMN = "mx-auto w-full max-w-[860px] px-12"

type T = ReturnType<typeof useT>

/** Keystone's view, asked again every second while its download runs. */
function useKeystone() {
  const [view, setView] = useState<KeystoneView | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const live = useRef(true)
  const ask = useCallback((tries = 0) => {
    clearTimeout(timer.current)
    act<KeystoneView>({ type: "keystone" })
      .then((v) => {
        if (!live.current) return
        setView(v)
        if (v.install.state === "downloading" && tries < 600) timer.current = setTimeout(() => ask(tries + 1), 1000)
      })
      .catch(() => {})
  }, [])
  useEffect(() => {
    live.current = true
    ask()
    return () => {
      live.current = false
      clearTimeout(timer.current)
    }
  }, [ask])
  return { view, ask }
}

/**
 * Mods: Keystone (src-tauri/src/keystone.rs), the open mod loader, is the only way to mods. Flat
 * rows as in Settings: Keystone itself (version, Install), the larp-family builds with their
 * mods switch, the game folder's mods as Keystone sees them, and doctor's findings. Sections with
 * nothing to say are hidden.
 */
export function ModsView() {
  const t = useT()
  const { view: v, ask } = useKeystone()
  const ready = !!v && v.installed && v.game_folder
  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(COLUMN, "flex items-start justify-between gap-6")}>
        <div className="min-w-0">
          <h2 className="font-display text-section font-semibold text-fg">{t("library.mods.title")}</h2>
          <p className="mt-1 text-secondary text-fg-3">{t("library.mods.description")}</p>
        </div>
        {v?.available && ready && (
          <Button size="sm" className="mt-0.5" onClick={() => void run({ type: "keystone_folder" })}>
            <FolderOpen /> {t("library.mods.openFolder")}
          </Button>
        )}
      </header>
      {!v ? null : !v.available ? (
        <Elsewhere />
      ) : (
        <div className={cn(COLUMN, "space-y-10 pt-8 pb-12")}>
          <FlatGroups>
            <KeystoneGroup view={v} ask={() => ask()} />
            {v.installed && <BuildsGroup builds={v.builds} ask={() => ask()} />}
            {v.installed && <ModsGroup view={v} ask={() => ask()} />}
            {ready && v.findings.length > 0 && (
              <Group title={t("library.mods.findings")}>
                {v.findings.map((f) => (
                  <Row
                    key={f.what}
                    label={
                      <span className="flex items-center gap-1.5">
                        {f.level === "error" && <AlertTriangle aria-hidden className="size-3.5 shrink-0 text-warn" />}
                        {f.what}
                      </span>
                    }
                    hint={f.fix}
                  />
                ))}
              </Group>
            )}
          </FlatGroups>
        </div>
      )}
    </div>
  )
}

/** Keystone is made for Windows: off it, that one calm line. */
function Elsewhere() {
  const t = useT()
  return (
    <div className={cn(COLUMN, "flex flex-1 flex-col items-center justify-center pb-24 text-center")}>
      <p className="max-w-[420px] text-body text-fg-2">{t("library.mods.windowsOnly")}</p>
    </div>
  )
}

/** Keystone itself: its version, or Install (the page's one primary button while it is missing). */
function KeystoneGroup({ view: v, ask }: { view: KeystoneView; ask(): void }) {
  const t = useT()
  const busy = v.install.state === "downloading"
  const install = () => void run({ type: "keystone_install" }).then(ask)
  let hint: string
  if (busy) hint = t("library.mods.installing")
  else if (!v.installed) hint = t("library.mods.missingHint")
  else if (v.outdated) hint = t("library.mods.outdated", { version: v.version ?? "" })
  else if (!v.managed) hint = v.version ? t("library.mods.onPath", { version: v.version }) : t("library.mods.onPathNoVersion")
  else hint = v.version ? t("library.mods.version", { version: v.version }) : t("library.mods.installed")
  // The launcher's own copy (or none yet) is installed or updated here; one on the PATH is the player's.
  const offer = !v.installed || (v.managed && v.outdated)
  return (
    <Group title={t("library.mods.keystone")}>
      <Row label={t("library.mods.keystoneLabel")} hint={hint}>
        {offer && (
          <Button size="sm" variant={v.installed ? "secondary" : "primary"} disabled={busy} onClick={install}>
            {busy ? <Spinner className="size-3.5" /> : <Download />} {t(v.installed ? "library.mods.update" : "library.mods.install")}
          </Button>
        )}
      </Row>
      {v.install.state === "failed" && (
        <p role="alert" className="py-3 text-secondary text-bad">
          {v.install.error}
        </p>
      )}
    </Group>
  )
}

/** The larp-family builds, each with its switch: Play loads the mods for the ones that are on. */
function BuildsGroup({ builds, ask }: { builds: KeystoneBuild[]; ask(): void }) {
  const t = useT()
  return (
    <Group title={t("library.mods.builds")} description={t("library.mods.buildsHint")}>
      {builds.length === 0 && <Row label={<span className="text-fg-3">{t("library.mods.noBuilds")}</span>} />}
      {builds.map((b) => (
        <BuildRow key={b.repo} build={b} ask={ask} />
      ))}
    </Group>
  )
}

function BuildRow({ build: b, ask }: { build: KeystoneBuild; ask(): void }) {
  const t = useT()
  const project = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === b.repo) : undefined))
  const alias = useAlias()
  const name = project ? alias(project).name : b.name
  return (
    <div className="flex min-h-16 items-center gap-4 py-3">
      {project ? <ProjectAvatar project={project} avatar={alias(project).avatar} size={32} /> : <span className="size-8 shrink-0 rounded-lg bg-fill-2" aria-hidden />}
      <div className="min-w-0 flex-1">
        <div className="truncate text-lead text-fg">{name}</div>
        <div className="mt-0.5 text-secondary text-fg-3">{t(b.on ? "library.mods.buildOn" : "library.mods.buildOff")}</div>
      </div>
      <Switch
        checked={b.on}
        onCheckedChange={(on) => void run({ type: "keystone_build", repo: b.repo, on }).then(ask)}
        aria-label={t("library.mods.buildSwitch", { build: name })}
      />
    </div>
  )
}

/** What Keystone's state word means to the player. */
function stateLine(t: T, m: KeystoneMod): string {
  switch (m.state) {
    case "ok":
      return t("library.mods.stateOk")
    case "disabled":
      return t("library.mods.stateOff")
    case "set-aside":
      return t("library.mods.stateSetAside")
    case "broken":
      return t("library.mods.stateBroken")
  }
}

/** The game folder's mods, as `keystone list` sees them. */
function ModsGroup({ view: v, ask }: { view: KeystoneView; ask(): void }) {
  const t = useT()
  const setView = useStore((s) => s.setView)
  if (!v.game_folder)
    return (
      <Group title={t("library.mods.mods")}>
        <Row label={t("library.mods.noGameFolder")}>
          <Button size="sm" onClick={() => setView("settings")}>
            {t("library.mods.goSettings")}
          </Button>
        </Row>
      </Group>
    )
  return (
    <Group title={t("library.mods.mods")}>
      {v.error && <Row label={<span className="text-bad">{t("library.mods.listFailed")}</span>} hint={v.error} />}
      {!v.error && v.mods.length === 0 && <Row label={<span className="text-fg-3">{t("library.mods.empty")}</span>} />}
      {v.mods.map((m) => (
        <ModRow key={m.id} mod={m} ask={ask} />
      ))}
    </Group>
  )
}

function ModRow({ mod: m, ask }: { mod: KeystoneMod; ask(): void }) {
  const t = useT()
  const trouble = m.state === "set-aside" || m.state === "broken"
  const parts = [m.version, stateLine(t, m)].filter(Boolean)
  return (
    <Row
      label={
        <span className={cn("flex items-center gap-1.5", m.state === "disabled" && "text-fg-3")}>
          {m.name}
          {trouble && <AlertTriangle aria-hidden className="size-3.5 shrink-0 text-warn" />}
        </span>
      }
      hint={
        <>
          {parts.join(" · ")}
          {trouble && m.problems[0] && <span className="mt-0.5 block text-fg-2">{m.problems[0]}</span>}
        </>
      }
    >
      {m.state === "set-aside" && (
        <Button size="sm" onClick={() => void run({ type: "keystone_fix", id: m.id }, t("library.mods.fixed", { mod: m.name })).then(ask)}>
          {t("library.mods.fix")}
        </Button>
      )}
      <Button size="sm" variant="ghost" onClick={() => void run({ type: "keystone_log", id: m.id })}>
        <FileText /> {t("library.mods.log")}
      </Button>
      <Switch
        checked={m.state !== "disabled"}
        onCheckedChange={(on) => void run({ type: "keystone_mod", id: m.id, on }).then(ask)}
        aria-label={t("library.mods.modSwitch", { mod: m.name })}
      />
    </Row>
  )
}
