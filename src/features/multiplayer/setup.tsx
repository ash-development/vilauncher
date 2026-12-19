import { useEffect, useRef, useState } from "react"
import type * as React from "react"
import { Check, ChevronLeft, ChevronRight, Copy, FileText } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { FlatGroups, Group } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { copyText } from "@/lib/api"
import { run } from "@/lib/store"
import type { MpCheck, MpCheckId, MpCheckState, MpFix, MpView } from "@/lib/types"
import { clsx } from "clsx"
import { cn } from "@/lib/utils"
import { ago } from "./parts"
import { hideAddress, hideIf } from "./mask"
import { NameButton, reviewPrivacy } from "./privacy"

/** The build picker's wrapper, so a "Pick a build" fix can put the focus on it. */
const PICKER = "mp-build-picker"

export function focusPicker() {
  document.getElementById(PICKER)?.querySelector("button")?.focus()
}

/** The builds any project runs on, by repo. */
function playableBuilds(v: MpView): { repo: string; name: string }[] {
  const seen = new Map<string, string>()
  for (const p of v.projects) for (const b of p.builds) if (!seen.has(b.repo)) seen.set(b.repo, b.name)
  return [...seen].map(([repo, name]) => ({ repo, name }))
}

/** A check's state: a plain status dot, a spinner while it runs. */
export function StateMark({ state }: { state: MpCheckState }) {
  if (state === "running") return <Spinner className="size-3.5 text-accent" />
  return (
    <span className="grid size-3.5 shrink-0 place-items-center" aria-hidden>
      <span className={cn("size-2 rounded-full", state === "ok" ? "bg-ok" : state === "warn" ? "bg-warn" : state === "bad" ? "bg-bad" : "bg-fg-4")} />
    </span>
  )
}

/** The checks that stop a Join; the rest are about hosting and live on the checks page. */
export const JOIN_CHECKS = new Set<MpCheckId>(["internet", "github-limit", "build", "client", "client-version", "clash"])
const HOST_CHECKS = new Set<MpCheckId>(["host-port", "host-firewall", "host-reachable"])

/**
 * The fix a check or a Join step offers, as one small button, or as a text link on a caption line
 * (`quiet`). Setting a client aside asks first (its files move, and can be put back); the firewall
 * rule says Windows will ask.
 */
export function FixButton({ fix, view: v, ask, pickBuild, quiet }: { fix: MpFix; view: MpView; ask(): void; pickBuild(): void; quiet?: boolean }) {
  const t = useT()
  const [confirming, setConfirming] = useState(false)
  const apply = () => void run({ type: "mp_fix", fix }).then(ask)
  const name = (id: string) => v.projects.find((p) => p.id === id)?.name ?? id
  const build = (repo: string) => playableBuilds(v).find((b) => b.repo === repo)?.name ?? repo
  // A plain function, not a component: the view polls every second and a new component type would lose focus.
  const b = (onClick: () => void, children: React.ReactNode, ghost = false) =>
    quiet ? (
      <button type="button" onClick={onClick} className="shrink-0 cursor-pointer text-caption text-accent-fg transition-colors hover:text-fg">
        {children}
      </button>
    ) : (
      <Button size="sm" variant={ghost ? "ghost" : "secondary"} onClick={onClick}>
        {children}
      </Button>
    )
  switch (fix.kind) {
    case "retry":
      return b(apply, t("multiplayer.fix.retry"))
    case "install":
      return b(apply, t("multiplayer.fix.install"))
    case "update":
      return b(apply, fix.to ? t("multiplayer.fix.updateTo", { version: fix.to }) : t("multiplayer.fix.update"))
    case "put-back":
      return b(apply, t("multiplayer.fix.putBack"), true)
    case "pick-build":
      return b(pickBuild, t("multiplayer.fix.pickBuild"))
    case "network-settings":
      return b(apply, t("multiplayer.fix.network"))
    case "review-privacy":
      return b(() => reviewPrivacy(fix.project), t("multiplayer.fix.reviewPrivacy", { project: name(fix.project) }))
    case "firewall":
      return (
        <Tooltip label={t("multiplayer.fix.firewallHint")}>
          <span className="inline-flex">
            {b(apply, t("multiplayer.fix.firewall"))}
          </span>
        </Tooltip>
      )
    case "set-aside":
      return (
        <>
          {b(() => setConfirming(true), t("multiplayer.fix.setAside"))}
          <Dialog
            open={confirming}
            onOpenChange={setConfirming}
            title={t("multiplayer.fix.setAsideTitle", { project: name(fix.project), build: build(fix.repo) })}
            description={t("multiplayer.fix.setAsideBody")}
            footer={
              <>
                <Button
                  variant="primary"
                  onClick={() => {
                    setConfirming(false)
                    apply()
                  }}
                >
                  {t("multiplayer.fix.setAside")}
                </Button>
                <Button variant="ghost" onClick={() => setConfirming(false)}>
                  {t("common.cancel")}
                </Button>
              </>
            }
          />
        </>
      )
  }
}

/**
 * One line under the header: "Playing with <build>", then in caption size Ready or the first
 * problem that stops a Join, with its fix as a text link, and "Checks ›" at the end.
 */
export function SetupLine({ view: v, ask, openChecks }: { view: MpView; ask(): void; openChecks(): void }) {
  const t = useT()
  const builds = playableBuilds(v)
  const checks = v.setup.checks.filter((c) => JOIN_CHECKS.has(c.id))
  const running = checks.some((c) => c.state === "running")
  const first = checks.find((c) => c.state === "bad") ?? checks.find((c) => c.state === "warn")
  return (
    <div className="flex min-h-9 items-center gap-3">
      <span className="shrink-0 text-secondary text-fg-2">{t("multiplayer.setup.playingWith")}</span>
      {builds.length > 0 ? (
        <div id={PICKER} className="shrink-0">
          <Select
            label={t("multiplayer.setup.playingWith")}
            placeholder={t("multiplayer.setup.pickBuild")}
            value={v.setup.build ?? ""}
            options={builds.map((b) => ({ value: b.repo, label: b.name }))}
            onChange={(repo) => void run({ type: "mp_setup_build", repo }).then(ask)}
          />
        </div>
      ) : (
        <span className="text-caption text-fg-3">{t("multiplayer.setup.noBuilds")}</span>
      )}
      <NameButton view={v} ask={ask} />
      <div className={clsx("ms-3 flex min-w-0 flex-1 items-center gap-3 text-caption", running || !first ? "text-fg-3" : first.state === "bad" ? "text-bad" : "text-warn")}>
        {running ? (
          <>
            <Spinner className="size-3 text-accent" /> {t("multiplayer.setup.checking")}
          </>
        ) : first ? (
          <>
            <span className="line-clamp-2 min-w-0">
              {hideIf(v.privacy.streamer, first.line)}
            </span>
            {first.fix && <FixButton quiet fix={first.fix} view={v} ask={ask} pickBuild={focusPicker} />}
          </>
        ) : (
          t("multiplayer.setup.ready")
        )}
      </div>
      <button type="button" onClick={openChecks} className="group flex shrink-0 cursor-pointer items-center gap-0.5 text-caption text-fg-3 transition-colors hover:text-fg">
        {t("multiplayer.setup.checks")}
        <ChevronRight className="size-3.5 text-fg-4 transition-colors group-hover:text-fg rtl:rotate-180" aria-hidden />
      </button>
    </div>
  )
}

/** Every check as a flat row under Joining and Hosting, then Check again. */
export function ChecksPage({ view: v, ask, back }: { view: MpView; ask(): void; back(): void }) {
  const t = useT()
  const build = playableBuilds(v).find((b) => b.repo === v.setup.build)
  const running = v.setup.checks.some((c) => c.state === "running")
  const pickBuild = () => {
    back()
    setTimeout(focusPicker, 50)
  }
  const joining = v.setup.checks.filter((c) => !HOST_CHECKS.has(c.id))
  const hosting = v.setup.checks.filter((c) => HOST_CHECKS.has(c.id))
  return (
    <div className="mx-auto w-full max-w-[860px] px-12 pb-12">
      <button type="button" onClick={back} className="flex cursor-pointer items-center gap-1 text-secondary text-fg-3 transition-colors hover:text-fg">
        <ChevronLeft className="size-4 rtl:rotate-180" aria-hidden /> {t("common.back")}
      </button>
      <header className="mt-5">
        <h2 className="font-display text-section font-semibold text-fg">{t("multiplayer.setup.checks")}</h2>
        <p className="mt-1 text-secondary text-fg-3">
          {build ? t("multiplayer.setup.checksFor", { build: build.name }) : t("multiplayer.setup.checksHintNoBuild")}
          {v.setup.checked_at !== null && ` · ${t("multiplayer.setup.checkedAt", { when: ago(v.setup.checked_at, Date.now()) })}`}
        </p>
      </header>
      <div className="space-y-8 pt-8">
        <FlatGroups>
          <Group title={t("multiplayer.setup.joining")}>
            {joining.map((c) => (
              <CheckRow key={c.id} check={c} view={v} ask={ask} pickBuild={pickBuild} />
            ))}
          </Group>
          {hosting.length > 0 && (
            <Group title={t("multiplayer.hosting")}>
              {hosting.map((c) => (
                <CheckRow key={c.id} check={c} view={v} ask={ask} pickBuild={pickBuild} />
              ))}
            </Group>
          )}
        </FlatGroups>
        <Button size="sm" variant="ghost" className="-ms-3" disabled={running} onClick={() => void run({ type: "mp_check", again: true }).then(ask)}>
          {t("multiplayer.setup.checkAgain")}
        </Button>
      </div>
    </div>
  )
}

function CheckRow({ check: c, view: v, ask, pickBuild }: { check: MpCheck; view: MpView; ask(): void; pickBuild(): void }) {
  const t = useT()
  return (
    <div className="flex min-h-12 items-center gap-3 py-2.5">
      <StateMark state={c.state} />
      <p className={clsx("min-w-0 flex-1 text-body", c.state === "skipped" ? "text-fg-3" : "text-fg")}>{hideIf(v.privacy.streamer, c.line)}</p>
      {c.state !== "running" &&
        (c.fix ? (
          <FixButton fix={c.fix} view={v} ask={ask} pickBuild={pickBuild} />
        ) : (
          // Whether friends can reach this PC is asked only on request: one public server is involved.
          c.id === "host-reachable" && (
            <Button size="sm" onClick={() => void run({ type: "mp_net_check" }).then(ask)}>
              {t("multiplayer.setup.checkNetwork")}
            </Button>
          )
        ))}
    </div>
  )
}

/** The hosting checks for one project's server that aren't fine, for its page. */
export function hostProblems(v: MpView, project: string): MpCheck[] {
  return v.setup.checks.filter(
    (c) => (c.id === "host-port" || c.id === "host-firewall") && (c.state === "warn" || c.state === "bad") && (!c.fix || !("project" in c.fix) || c.fix.project === project),
  )
}

/**
 * The Join sheet: the steps as they run, what to do now, and after the game closed what went wrong.
 * Copy details gives a scrubbed text for a bug report.
 */
export function JoinSheet({ view: v, ask }: { view: MpView; ask(): void }) {
  const t = useT()
  const j = v.join
  const [copied, setCopied] = useState<"address" | "details" | null>(null)
  const streamer = v.privacy.streamer
  useEffect(() => {
    if (!copied) return
    const id = setTimeout(() => setCopied(null), 2000)
    return () => clearTimeout(id)
  }, [copied])
  // The hint says the address is copied ("press F8 and paste"): copy it once, when the hint first shows.
  const hintFor = j?.hint && j.address ? `${j.project}|${j.address}` : null
  const copiedFor = useRef<string | null>(null)
  useEffect(() => {
    if (!hintFor || copiedFor.current === hintFor || !j?.address) return
    copiedFor.current = hintFor
    void copyText(j.address).then(() => setCopied("address"))
  }, [hintFor, j?.address])
  const close = () => void run({ type: "mp_join_close" }).then(ask)
  if (!j) return null
  const project = v.projects.find((p) => p.id === j.project)
  const projectName = project?.name ?? j.project
  const pickBuild = () => {
    close()
    setTimeout(focusPicker, 250)
  }
  const details = () =>
    void run<string>({ type: "mp_details" }).then((text) => {
      if (text) void copyText(text).then(() => setCopied("details"))
    })
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && close()}
      title={t("multiplayer.join.title", { name: j.server_name ?? projectName })}
      description={j.address ? `${projectName} · ${hideAddress(streamer, j.address)}` : projectName}
      footer={
        <>
          <Button onClick={close}>{t("common.close")}</Button>
          <Button variant="ghost" onClick={details}>
            {copied === "details" ? <Check /> : <Copy />} {t(copied === "details" ? "multiplayer.join.copied" : "multiplayer.join.copyDetails")}
          </Button>
        </>
      }
    >
      <div className="divide-y divide-line border-y border-line">
        {j.steps.map((s) => (
          <div key={s.id} className="flex min-h-11 items-center gap-3 py-2.5">
            <StateMark state={s.state} />
            <p className={clsx("min-w-0 flex-1 text-body", s.state === "bad" ? "text-bad" : s.state === "warn" ? "text-warn" : "text-fg")}>{hideIf(streamer, s.line)}</p>
            {s.fix && s.state !== "running" && <FixButton fix={s.fix} view={v} ask={ask} pickBuild={pickBuild} />}
          </div>
        ))}
      </div>
      {j.hint && (
        <div className="mt-4 flex items-center gap-3">
          <p className="min-w-0 flex-1 text-body text-fg">{hideIf(streamer, j.hint)}</p>
          {j.address && (
            <Button size="sm" onClick={() => void copyText(j.address!).then(() => setCopied("address"))}>
              {copied === "address" ? <Check /> : <Copy />} {t(copied === "address" ? "multiplayer.join.copied" : "multiplayer.join.copyAddress")}
            </Button>
          )}
        </div>
      )}
      {j.problem && (
        <div className="mt-4 space-y-1.5">
          <p className="text-body text-bad">{t(`multiplayer.problems.${j.problem.code}`)}</p>
          {j.problem.line && (
            <p dir="ltr" className="font-mono text-caption break-words text-fg-3">
              {hideIf(streamer, j.problem.line)}
            </p>
          )}
          {j.problem.code === "quarantined" && <p className="text-body text-fg-2">{t("multiplayer.join.quarantinedHint")}</p>}
          {j.problem.log_index !== null && (
            <Button size="sm" variant="ghost" className="-ms-3" onClick={() => void run({ type: "mp_log", id: j.project, index: j.problem!.log_index! })}>
              <FileText /> {t("multiplayer.join.openLog")}
            </Button>
          )}
        </div>
      )}
    </Dialog>
  )
}
