import { useCallback, useEffect, useRef, useState } from "react"
import { Users } from "lucide-react"
import { avatarBase, avatarUrl } from "@/lib/avatar"
import { formatList, intlLocale, t as translate, type useT } from "@/i18n"
import { act } from "@/lib/api"
import type { MpProject, MpView } from "@/lib/types"
import { cn } from "@/lib/utils"

type T = ReturnType<typeof useT>

/** The tab's view, asked again every second while a job works or a server runs (ten minutes at most). */
export function useMultiplayer() {
  const [view, setView] = useState<MpView | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const live = useRef(true)
  const ask = useCallback((tries = 0) => {
    clearTimeout(timer.current)
    act<MpView>({ type: "mp" })
      .then((v) => {
        if (!live.current) return
        setView(v)
        // A job, a running server, a check at work or a Join under way: ask again in a second.
        const busy =
          v.hosting.length > 0 ||
          v.projects.some((p) => p.job.state === "working") ||
          v.setup.checks.some((c) => c.state === "running") ||
          (v.join !== null && v.join.state !== "failed")
        if (busy && tries < 600) timer.current = setTimeout(() => ask(tries + 1), 1000)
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
  return { view, ask: () => ask() }
}

/** The runtime ids' names (names stay as they are in every language). */
const RUNTIMES: Record<string, string> = {
  "cnf-larp": "larp",
  vodka: "VODKA",
  victory: "VIctory",
  revictory: "ReVIctory",
  darner: "Darner",
}

/** "larp, VODKA and VIctory", or "any build". */
export function runtimeNames(ids: string[]): string {
  if (ids.includes("*")) return translate("multiplayer.anyBuild")
  return formatList(ids.map((id) => RUNTIMES[id] ?? id))
}

/** "UDP 30120 and TCP 30122". */
export function portsText(ports: { port: number; proto: "udp" | "tcp" }[]): string {
  return formatList(ports.map((p) => `${p.proto.toUpperCase()} ${p.port}`))
}

/** How long a server has run, in minutes under two hours, else hours. */
export function upText(t: T, seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60))
  return minutes < 120 ? t("multiplayer.upMinutes", { count: minutes }) : t("multiplayer.upHours", { count: Math.round(minutes / 60) })
}

/** A Keystone client that can't be installed yet: Keystone or the game folder is missing. */
export function needsSetup(v: MpView, p: MpProject): boolean {
  return p.how === "keystone" && (!v.keystone || !v.game_folder)
}

/** The row's second line: what it is and what is installed, or the job at work, or why it failed. */
export function statusLine(t: T, v: MpView, p: MpProject): { text: string; bad?: boolean; busy?: boolean } {
  if (p.job.state === "working") {
    const what = t(`multiplayer.working.${p.job.what}`)
    return { text: p.job.done === null ? what : `${what} ${Math.round(p.job.done * 100)}%`, busy: true }
  }
  if (p.job.state === "failed") return { text: p.job.error, bad: true }
  const kind = t(`multiplayer.kinds.${p.kind}`)
  let detail: string
  if (p.installed !== null) detail = p.installed ? t("multiplayer.installed", { version: p.installed }) : t("multiplayer.installedNoVersion")
  else if (needsSetup(v, p) && p.builds.length > 0) detail = t("multiplayer.needsSetup")
  else detail = t("multiplayer.worksWith", { runtimes: runtimeNames(p.runtimes) })
  return { text: `${kind} · ${detail}` }
}

/** The team's picture (GitHub, Gitea or Forgejo), or a quiet icon for a project with none. */
export function MpAvatar({ project: p, size = 32, className }: { project: MpProject; size?: number; className?: string }) {
  const [failed, setFailed] = useState(false)
  const style = { width: size, height: size, borderRadius: size * 0.24 }
  const repo = p.repo ?? ""
  const base = avatarBase({ repo, owner: repo && !repo.includes("://") ? repo.split("/")[0] : null })
  if (base && !failed)
    return (
      <img
        src={avatarUrl(base, size * 3)}
        alt=""
        style={style}
        draggable={false}
        loading="lazy"
        onError={() => setFailed(true)}
        className={cn("shrink-0 bg-fill-2 object-cover ring-1 ring-line ring-inset", className)}
      />
    )
  return (
    <span style={style} className={cn("grid shrink-0 place-items-center bg-fill-3 text-fg-2 ring-1 ring-line ring-inset", className)}>
      <Users style={{ width: size * 0.5, height: size * 0.5 }} strokeWidth={1.75} />
    </span>
  )
}

/** "20 sec. ago", "3 min. ago", in the window's language. */
export function ago(at: number, now: number): string {
  const s = Math.round(at - now / 1000)
  const f = new Intl.RelativeTimeFormat(intlLocale(), { numeric: "auto", style: "short" })
  if (Math.abs(s) < 60) return f.format(Math.min(0, s), "second")
  if (Math.abs(s) < 3600) return f.format(Math.round(s / 60), "minute")
  return f.format(Math.round(s / 3600), "hour")
}
