import { useEffect, useRef, useState } from "react"
import type * as React from "react"
import { ChevronRight, Download } from "lucide-react"
import { Button } from "@/components/ui/button"
import { FlatGroups, Group, Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { run, useStore } from "@/lib/store"
import type { MpProject, MpView } from "@/lib/types"
import { clsx } from "clsx"
import { cn } from "@/lib/utils"
import { MpAvatar, needsSetup, portsText, statusLine, upText, useMultiplayer } from "./parts"
import { hideIf } from "./mask"
import { PRIVACY_ID, readBeforeInstall, REVIEW_PRIVACY, StreamerToggle } from "./privacy"
import { ProjectPage } from "./project-page"
import { ServersView } from "./servers-view"
import { ChecksPage, JoinSheet } from "./setup"

/** The page's column, as wide as the Mods page's. */
const COLUMN = "mx-auto w-full max-w-[860px] px-12"

/**
 * Multiplayer (src-tauri/src/multiplayer.rs, docs/MULTIPLAYER.md), in two views. Servers (the
 * default): every project's public server list in one (servers-view.tsx). Projects: the community's
 * online and co-op projects as flat rows, those that run on one of the player's builds first, the
 * rest behind "Show N", and the servers the player hosts first while any run. A project row opens
 * the project's own page. The checks page (setup.tsx) opens from the Servers view's setup line.
 */
export function MultiplayerView() {
  const t = useT()
  const { view: v, ask } = useMultiplayer()
  const [open, setOpen] = useState<string | null>(null)
  const [checks, setChecks] = useState(false)
  const [showOthers, setShowOthers] = useState(false)
  const tab = useStore((s) => s.mpTab)
  const setTab = useStore((s) => s.setMpTab)
  const pane = useRef<HTMLDivElement>(null)
  // Going in and out of a project's page starts at the top.
  useEffect(() => {
    pane.current?.scrollTo({ top: 0 })
  }, [open, checks])
  // The review-privacy fix: close the Join sheet, open the project's page at its Privacy group.
  const [review, setReview] = useState<string | null>(null)
  const joining = !!v?.join
  useEffect(() => {
    const go = (e: Event) => {
      const id = (e as CustomEvent<string>).detail
      if (joining) void run({ type: "mp_join_close" }).then(ask)
      setChecks(false)
      setOpen(id)
      setReview(id)
    }
    window.addEventListener(REVIEW_PRIVACY, go)
    return () => window.removeEventListener(REVIEW_PRIVACY, go)
  }, [joining, ask])
  useEffect(() => {
    if (!review || open !== review) return
    // After the page's own scroll to the top.
    setTimeout(() => document.getElementById(PRIVACY_ID)?.scrollIntoView({ block: "start" }), 50)
    setReview(null)
  }, [review, open])
  const project = v && open ? v.projects.find((p) => p.id === open) : undefined
  const mine = v ? v.projects.filter((p) => p.builds.length > 0) : []
  const others = v ? v.projects.filter((p) => p.builds.length === 0) : []
  return (
    <div ref={pane} className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      {v && <JoinSheet view={v} ask={ask} />}
      {v && checks ? (
        <ChecksPage view={v} ask={ask} back={() => setChecks(false)} />
      ) : v && project ? (
        <ProjectPage view={v} project={project} ask={ask} back={() => setOpen(null)} />
      ) : (
        <>
          <header className={cn(COLUMN)}>
            <div className="flex items-center justify-between gap-6">
              <h2 className="font-display text-section font-semibold text-fg">{t("multiplayer.title")}</h2>
              <Segmented
              className="shrink-0"
              label={t("multiplayer.views.label")}
              value={tab}
              onChange={setTab}
              options={[
                { value: "servers", label: t("multiplayer.views.servers") },
                { value: "projects", label: t("multiplayer.views.projects") },
              ]}
            />
            </div>
            <p className="mt-1 truncate text-secondary text-fg-3">{t("multiplayer.description")}</p>
          </header>
          {v && tab === "servers" && (
            <div className={cn(COLUMN, "pt-5 pb-12")}>
              <ServersView view={v} ask={ask} openChecks={() => setChecks(true)} />
              <PageFoot view={v} ask={ask} className="pt-10" />
            </div>
          )}
          {v && tab === "projects" && (
            <div className={cn(COLUMN, "space-y-10 pt-6 pb-12")}>
              <FlatGroups>
                {v.hosting.length > 0 && (
                  <Group title={t("multiplayer.hosting")}>
                    {v.hosting.map((h) => (
                      <Row key={h.id} label={h.name} hint={`${portsText(h.ports)} · ${upText(t, h.up)}`}>
                        <Button size="sm" onClick={() => void run({ type: "mp_server", id: h.id, on: false }).then(ask)}>
                          {t("common.stop")}
                        </Button>
                      </Row>
                    ))}
                  </Group>
                )}
                <Group title={t("multiplayer.forYou")}>
                  {mine.length === 0 && <Row label={<span className="text-fg-3">{t("multiplayer.forYouEmpty")}</span>} />}
                  {mine.map((p) => (
                    <ProjectRow key={p.id} view={v} project={p} ask={ask} open={() => setOpen(p.id)} />
                  ))}
                </Group>
                {others.length > 0 && (
                  <Group
                    title={t("multiplayer.others")}
                    description={t("multiplayer.othersHint")}
                    // Folded, the empty list keeps one hairline under the title.
                    className={cn(!showOthers && "[&>div:last-child]:border-b-0")}
                    action={
                      <button
                        type="button"
                        onClick={() => setShowOthers((s) => !s)}
                        aria-expanded={showOthers}
                        className="cursor-pointer rounded-xs text-secondary text-accent-fg transition-colors hover:text-fg"
                      >
                        {showOthers ? t("multiplayer.hide") : t("multiplayer.show", { count: others.length })}
                      </button>
                    }
                  >
                    {showOthers && others.map((p) => <ProjectRow key={p.id} view={v} project={p} ask={ask} open={() => setOpen(p.id)} />)}
                  </Group>
                )}
              </FlatGroups>
              <PageFoot view={v} ask={ask} />
            </div>
          )}
        </>
      )}
    </div>
  )
}

/** One project: avatar, name, what it is or what is installed, its one action and the way into its page. */
function ProjectRow({ view: v, project: p, ask, open }: { view: MpView; project: MpProject; ask(): void; open(): void }) {
  const t = useT()
  const line = statusLine(t, v, p)
  const busy = p.job.state === "working"
  const action = rowAction(v, p)
  const press = (e: React.MouseEvent) => {
    e.stopPropagation()
    if (action === "open") void run({ type: "mp_open", id: p.id }).then(ask)
    // A project's notes and what it keeps on are read before it installs: then Install opens its page.
    else if (action === "install" && readBeforeInstall(p)) open()
    else void run({ type: "mp_install", id: p.id }).then(ask)
  }
  return (
    <div className="group flex min-h-16 cursor-pointer items-center gap-4 py-3" onClick={open}>
      <MpAvatar project={p} />
      <button type="button" onClick={open} className="min-w-0 flex-1 cursor-pointer text-start" aria-label={t("multiplayer.details", { project: p.name })}>
        <div className="truncate text-lead text-fg">{p.name}</div>
        <div className={clsx("mt-0.5 truncate text-secondary", line.bad ? "text-bad" : "text-fg-3")} role={line.bad ? "alert" : undefined}>
          {line.bad ? hideIf(v.privacy.streamer, line.text) : line.text}
        </div>
      </button>
      {busy ? (
        <Spinner className="size-4 text-accent" />
      ) : (
        action && (
          <Button size="sm" onClick={press}>
            {action === "install" && <Download />}
            {t(action === "install" ? "common.install" : action === "update" ? "common.update" : "multiplayer.open")}
          </Button>
        )
      )}
      <ChevronRight className="size-4 shrink-0 text-fg-4 transition-colors group-hover:text-fg rtl:rotate-180" aria-hidden />
    </div>
  )
}

/** The row's one action: Update before Open, Install where the launcher can install it. */
function rowAction(v: MpView, p: MpProject): "install" | "update" | "open" | null {
  if (p.how === "listed") return null
  if (p.installed !== null) {
    if (p.update) return "update"
    return p.how === "keystone" ? null : "open"
  }
  if (needsSetup(v, p)) return null
  return "install"
}

/** The foot of both views: the catalog's survey date, the legal notice to read again, and streamer mode. */
function PageFoot({ view: v, ask, className }: { view: MpView; ask(): void; className?: string }) {
  const t = useT()
  const open = useStore((s) => s.open)
  return (
    <p className={clsx("text-caption text-fg-4", className)}>
      {t("multiplayer.checked", { date: v.checked })}
      {" · "}
      <button type="button" onClick={() => open({ kind: "notice" })} className="cursor-pointer transition-colors hover:text-fg-2">
        {t("settings.about.legal")}
      </button>
      {" · "}
      <StreamerToggle view={v} ask={ask} />
    </p>
  )
}
