import { useState } from "react"
import type * as React from "react"
import { ChevronLeft, Download, ExternalLink, FileText } from "lucide-react"
import { Button } from "@/components/ui/button"
import { FlatGroups, Group, Row } from "@/components/ui/group"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { relativeTime } from "@/features/library/activity-feed"
import { useT } from "@/i18n"
import { openLink } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { MpBuild, MpProject, MpView } from "@/lib/types"
import { clsx } from "clsx"
import { cn } from "@/lib/utils"
import { MpAvatar, needsSetup, portsText, runtimeNames, upText } from "./parts"
import { hideIf } from "./mask"
import { PrivacyGroup, privacyNotes } from "./privacy"
import { FixButton, hostProblems } from "./setup"

const COLUMN = "mx-auto w-full max-w-[860px] px-12"

/**
 * A project's own page: who makes it and what to know (its notes, as plain lines), then Play (its
 * client, installed and loaded the way the project works), Server, Logs and Remove.
 */
export function ProjectPage({ view: v, project: p, ask, back }: { view: MpView; project: MpProject; ask(): void; back(): void }) {
  const t = useT()
  const notes = p.notes.filter((n) => !privacyNotes(p).has(n))
  return (
    <div className={cn(COLUMN, "pb-12")}>
      <button type="button" onClick={back} className="flex cursor-pointer items-center gap-1 text-secondary text-fg-3 transition-colors hover:text-fg">
        <ChevronLeft className="size-4 rtl:rotate-180" aria-hidden /> {t("common.back")}
      </button>
      <header className="mt-5 flex items-center gap-4">
        <MpAvatar project={p} size={48} />
        <div className="min-w-0">
          <h2 className="truncate font-display text-section font-semibold text-fg">{p.name}</h2>
          <p className="mt-0.5 text-secondary text-fg-3">
            {t("multiplayer.page.by", { team: p.team, license: p.license })}
            {" · "}
            <Link url={p.url}>{t("multiplayer.page.source")}</Link>
            {p.servers_page && (
              <>
                {" · "}
                <Link url={p.servers_page}>{t("multiplayer.page.serverList")}</Link>
              </>
            )}
          </p>
        </div>
      </header>
      {/* A note the Privacy group already says is left out here. */}
      {notes.length > 0 && <p className="mt-4 max-w-[72ch] text-caption text-fg-3">{notes.map((n) => t(`multiplayer.notes.${n}`)).join(" · ")}</p>}
      <div className="space-y-10 pt-8">
        <FlatGroups>
          {/* Before Install, what the client does with the player's data comes first. */}
          {p.installed === null && <PrivacyGroup project={p} ask={ask} />}
          <PlayGroup view={v} project={p} ask={ask} />
          {p.installed !== null && <PrivacyGroup project={p} ask={ask} />}
          <ServerGroup view={v} project={p} ask={ask} />
          <LogsGroup project={p} streamer={v.privacy.streamer} />
          {(p.installed !== null || p.server?.installed) && <RemoveGroup project={p} ask={ask} />}
        </FlatGroups>
      </div>
    </div>
  )
}

function Link({ url, children }: { url: string; children: React.ReactNode }) {
  return (
    <button type="button" onClick={() => openLink(url)} className="cursor-pointer text-accent-fg transition-colors hover:text-fg">
      {children}
    </button>
  )
}

/**
 * One row that says what happens when the player plays (the project's auto level) and the one
 * action: Install, Update while an update waits, else Open. Keystone clients add a switch per build.
 */
function PlayGroup({ view: v, project: p, ask }: { view: MpView; project: MpProject; ask(): void }) {
  const t = useT()
  const setView = useStore((s) => s.setView)
  const job = p.job.state === "working" ? p.job.what : null
  const busy = job !== null
  const setup = needsSetup(v, p)
  const install = () => void run({ type: "mp_install", id: p.id }).then(ask)
  const open = () => void run({ type: "mp_open", id: p.id }).then(ask)
  const state =
    job === "install" || job === "update" || job === "remove"
      ? t(`multiplayer.working.${job}`)
      : p.installed === null
        ? t("multiplayer.page.notInstalled")
        : p.installed
          ? t("multiplayer.installed", { version: p.installed })
          : t("multiplayer.installedNoVersion")
  let action: React.ReactNode = null
  if (p.installed === null && setup) action = <Button size="sm" onClick={() => setView("mods")}>{t("multiplayer.page.goMods")}</Button>
  else if (p.installed === null)
    action = (
      <Button size="sm" variant="primary" disabled={busy} onClick={install}>
        {job === "install" ? <Spinner className="size-3.5 text-white" /> : <Download />} {t("common.install")}
      </Button>
    )
  else if (p.update)
    action = (
      <Button size="sm" disabled={busy} onClick={install}>
        {job === "update" ? <Spinner className="size-3.5" /> : <Download />} {p.latest ? t("multiplayer.page.updateTo", { version: p.latest }) : t("common.update")}
      </Button>
    )
  else if (p.how === "launcher" || p.how === "overlay")
    action = (
      <Button size="sm" variant="primary" disabled={busy} onClick={open}>
        {t(p.how === "overlay" ? "multiplayer.page.playCoop" : "multiplayer.open")}
      </Button>
    )
  return (
    <Group title={t("multiplayer.page.play")}>
      {p.how === "listed" ? (
        <Row label={t("multiplayer.page.listed")} hint={t("multiplayer.page.listedHint")}>
          <Button size="sm" onClick={() => openLink(p.url)}>
            <ExternalLink /> {t("multiplayer.page.openPage")}
          </Button>
        </Row>
      ) : (
        <>
          <Row label={t(`multiplayer.auto.${p.auto}`)} hint={setup && p.installed === null ? t("multiplayer.page.setupHint", { project: p.name }) : state}>
            {action}
          </Row>
          {/* The switches come once it is installed; until then the list says where it runs. */}
          {p.how === "keystone" &&
            (p.builds.length === 0 ? (
              <Row label={<span className="text-fg-3">{t("multiplayer.page.noBuilds", { runtimes: runtimeNames(p.runtimes) })}</span>} />
            ) : (
              p.installed !== null && p.builds.map((b) => <BuildRow key={b.repo} project={p} build={b} ask={ask} />)
            ))}
        </>
      )}
      {p.job.state === "failed" && (
        <p role="alert" className="py-3 text-secondary text-bad">
          {hideIf(v.privacy.streamer, p.job.error)}
        </p>
      )}
    </Group>
  )
}

/** A Keystone client's switch for one build: Play of that build loads it, and no other multiplayer client. */
function BuildRow({ project: p, build: b, ask }: { project: MpProject; build: MpBuild; ask(): void }) {
  const t = useT()
  const label = t("multiplayer.page.loadOn", { project: p.name, build: b.name })
  return (
    <Row label={label}>
      <Switch
        checked={b.on}
        disabled={p.job.state === "working"}
        onCheckedChange={(on) => void run({ type: "mp_build", id: p.id, repo: b.repo, on }).then(ask)}
        aria-label={label}
      />
    </Row>
  )
}

/** The project's server in one row: download it, start and stop it; port and firewall problems under it. */
function ServerGroup({ view: v, project: p, ask }: { view: MpView; project: MpProject; ask(): void }) {
  const t = useT()
  const s = p.server
  if (!s)
    return (
      <Group title={t("multiplayer.page.server")}>
        <Row label={<span className="text-fg-3">{t("multiplayer.page.noServer")}</span>} />
      </Group>
    )
  const downloading = p.job.state === "working" && p.job.what === "server"
  const busy = p.job.state === "working"
  const up = v.hosting.find((h) => h.id === p.id)?.up
  const problems = s.running ? hostProblems(v, p.id) : []
  return (
    <Group title={t("multiplayer.page.server")}>
      <Row
        label={t("multiplayer.page.host", { ports: portsText(s.ports) })}
        hint={
          downloading
            ? t("multiplayer.working.server")
            : s.running
              ? up !== undefined
                ? upText(t, up)
                : t("multiplayer.page.serverRunning")
              : !s.installed
                ? t("multiplayer.page.serverMissing")
                : s.version
                  ? t("multiplayer.page.serverVersion", { version: s.version })
                  : t("multiplayer.page.serverReady")
        }
      >
        {!s.installed ? (
          <Button size="sm" disabled={busy} onClick={() => void run({ type: "mp_server_install", id: p.id }).then(ask)}>
            {downloading ? <Spinner className="size-3.5" /> : <Download />} {t("multiplayer.page.serverDownload")}
          </Button>
        ) : (
          <Button size="sm" disabled={busy} onClick={() => void run({ type: "mp_server", id: p.id, on: !s.running }).then(ask)}>
            {t(s.running ? "common.stop" : "multiplayer.page.start")}
          </Button>
        )}
      </Row>
      {problems.map((c) => (
        <div key={c.id} className={clsx("flex items-center gap-3 py-2.5 text-caption", c.state === "bad" ? "text-bad" : "text-warn")}>
          <span className="min-w-0 flex-1">{hideIf(v.privacy.streamer, c.line)}</span>
          {c.fix && <FixButton quiet fix={c.fix} view={v} ask={ask} pickBuild={() => {}} />}
        </div>
      ))}
    </Group>
  )
}

/** The log files the project documents, and the launcher's own for its server: the file's name, where it is, whose it is and when it changed. */
function LogsGroup({ project: p, streamer }: { project: MpProject; streamer: boolean }) {
  const t = useT()
  return (
    <Group title={t("multiplayer.page.logs")}>
      {p.logs.length === 0 && <Row label={<span className="text-fg-3">{t("multiplayer.page.noLogs")}</span>} />}
      {p.logs.map((log, index) => {
        const when = log.exists && log.modified !== null ? relativeTime(new Date(log.modified * 1000).toISOString()) : null
        return (
          <Row
            key={`${log.name}-${log.path}`}
            label={<span dir="ltr">{log.path.split(/[\\/]/).filter(Boolean).pop() ?? log.path}</span>}
            hint={
              <>
                <span dir="ltr" className="block truncate font-mono text-caption text-fg-3">
                  {hideIf(streamer, log.path)}
                </span>
                <span className="mt-0.5 block">
                  {t(`multiplayer.page.logNames.${log.name}`)} · {when ? t("multiplayer.page.logUpdated", { when }) : t("multiplayer.page.logMissing")}
                </span>
              </>
            }
          >
            <Button size="sm" variant="ghost" disabled={!log.exists} onClick={() => void run({ type: "mp_log", id: p.id, index })}>
              <FileText /> {t("multiplayer.open")}
            </Button>
          </Row>
        )
      })}
    </Group>
  )
}

/** Takes the client and the server files out, after a second press. */
function RemoveGroup({ project: p, ask }: { project: MpProject; ask(): void }) {
  const t = useT()
  const [confirming, setConfirming] = useState(false)
  const busy = p.job.state === "working"
  return (
    <Group>
      <Row label={t("multiplayer.page.remove")} hint={p.job.state === "working" && p.job.what === "remove" ? t("multiplayer.working.remove") : t("multiplayer.page.removeHint")}>
        {confirming ? (
          <>
            <Button size="sm" variant="ghost" onClick={() => setConfirming(false)}>
              {t("common.cancel")}
            </Button>
            <Button
              size="sm"
              variant="danger"
              disabled={busy}
              onClick={() => {
                setConfirming(false)
                void run({ type: "mp_remove", id: p.id }).then(ask)
              }}
            >
              {t("common.remove")}
            </Button>
          </>
        ) : (
          <Button size="sm" variant="ghost" disabled={busy} onClick={() => setConfirming(true)}>
            {busy && p.job.state === "working" && p.job.what === "remove" ? <Spinner className="size-3.5" /> : null}
            {t("common.remove")}
          </Button>
        )}
      </Row>
    </Group>
  )
}
