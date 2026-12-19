import { useCallback, useEffect, useMemo, useState } from "react"
import { RefreshCw, Search } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { formatList, useT } from "@/i18n"
import { act } from "@/lib/api"
import type { MpProject, MpServerEntry, MpServers, MpView } from "@/lib/types"
import { ago, runtimeNames } from "./parts"
import { hideAddress, hideIf } from "./mask"
import { useJoin } from "./privacy"
import { SetupLine } from "./setup"

/** Rows shown before "Show N more". */
const PAGE = 50

/**
 * The server browser: the setup line, one search field, then the servers the chosen build can
 * join, most players first. Servers that need another build wait behind one caption line. A row
 * opens in place for its description, version and tags, and address. Every row's one action is
 * Join; the Join sheet copies the address or opens the link, as the client needs.
 */
export function ServersView({ view: v, ask, openChecks }: { view: MpView; ask(): void; openChecks(): void }) {
  const t = useT()
  const [data, setData] = useState<MpServers | null>(null)
  const [busy, setBusy] = useState(false)
  const [query, setQuery] = useState("")
  const [showAll, setShowAll] = useState(false)
  const [limit, setLimit] = useState(PAGE)
  const [open, setOpen] = useState<string | null>(null)
  const now = useNow(5000)
  const load = useCallback((again: boolean) => {
    setBusy(true)
    act<MpServers>(again ? { type: "mp_servers", again: true } : { type: "mp_servers" })
      .then(setData)
      .catch(() => {})
      .finally(() => setBusy(false))
  }, [])
  useEffect(() => {
    load(false)
  }, [load])

  const projects = useMemo(() => new Map(v.projects.map((p) => [p.id, p])), [v.projects])
  // Playable means: the chosen build runs the server's project.
  const playable = useCallback(
    (s: MpServerEntry) => {
      const p = projects.get(s.project)
      return v.setup.build ? !!p?.builds.some((b) => b.repo === v.setup.build) : s.playable
    },
    [projects, v.setup.build],
  )
  const { yours, rest } = useMemo(() => {
    const q = query.trim().toLowerCase()
    const all = (data?.servers ?? [])
      .filter((s) => !q || [s.name, projects.get(s.project)?.name ?? s.project, ...s.tags].some((x) => x.toLowerCase().includes(q)))
      .sort((a, b) => b.players - a.players)
    return { yours: all.filter(playable), rest: all.filter((s) => !playable(s)) }
  }, [data, query, projects, playable])
  const shown = showAll ? [...yours, ...rest] : yours
  const failed = data?.lists.filter((l) => !l.ok) ?? []
  const allFailed = !!data && failed.length === data.lists.length
  const { join, dialogs } = useJoin(v, ask)

  return (
    <div>
      {dialogs}
      <SetupLine view={v} ask={ask} openChecks={openChecks} />
      <label className="relative mt-5 block">
        <Search className="pointer-events-none absolute top-1/2 start-3 size-4 -translate-y-1/2 text-fg-4" aria-hidden />
        <input
          type="search"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value)
            setLimit(PAGE)
          }}
          placeholder={t("multiplayer.servers.search")}
          aria-label={t("multiplayer.servers.search")}
          spellCheck={false}
          className="h-9 w-full rounded-md border border-line bg-fill-1 ps-9 pe-10 text-secondary text-fg transition-colors placeholder:text-fg-4 hover:border-line-2 focus-visible:border-accent/60 focus-visible:bg-fill-2 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none [&::-webkit-search-cancel-button]:hidden"
        />
        <span className="absolute top-1/2 end-1 -translate-y-1/2">
          <Tooltip label={data ? t("multiplayer.servers.refresh", { when: ago(data.read_at, now) }) : t("multiplayer.servers.refreshNow")}>
            <button
              type="button"
              disabled={busy}
              onClick={(e) => {
                e.preventDefault()
                load(true)
              }}
              aria-label={t("multiplayer.servers.refreshNow")}
              className="grid size-7 cursor-pointer place-items-center rounded-sm text-fg-3 transition-colors hover:bg-fill-2 hover:text-fg disabled:cursor-default"
            >
              {busy ? <Spinner className="size-3.5" /> : <RefreshCw className="size-3.5" />}
            </button>
          </Tooltip>
        </span>
      </label>
      {!data ? (
        <Skeleton />
      ) : shown.length === 0 ? (
        <p className="mt-4 border-y border-line py-10 text-center text-body text-fg-3">
          {query.trim() && rest.length === 0 ? t("multiplayer.servers.emptyFilter") : allFailed ? t("multiplayer.servers.emptyFailed") : t("multiplayer.servers.empty")}
        </p>
      ) : (
        <div className="mt-4 divide-y divide-line border-y border-line">
          {shown.slice(0, limit).map((s) => {
            const key = `${s.project}|${s.address}`
            return (
              <ServerRow
                key={key}
                server={s}
                project={projects.get(s.project)}
                playable={playable(s)}
                open={open === key}
                toggle={() => setOpen(open === key ? null : key)}
                join={() => join({ project: s.project, address: s.address, server_name: s.name })}
                streamer={v.privacy.streamer}
              />
            )
          })}
        </div>
      )}
      {shown.length > limit && (
        <button type="button" onClick={() => setLimit((n) => n + PAGE)} className="mt-3 cursor-pointer text-secondary text-accent-fg transition-colors hover:text-fg">
          {t("multiplayer.servers.showMore", { count: Math.min(PAGE, shown.length - limit) })}
        </button>
      )}
      {rest.length > 0 && (
        <p className="mt-3 text-caption text-fg-4">
          {t("multiplayer.servers.more", { count: rest.length })}{" "}
          <button type="button" onClick={() => setShowAll((x) => !x)} aria-expanded={showAll} className="cursor-pointer text-accent-fg transition-colors hover:text-fg">
            {showAll ? t("multiplayer.servers.hideThem") : t("multiplayer.servers.showThem")}
          </button>
        </p>
      )}
      {/* When every list failed the empty line already says so. */}
      {failed.length > 0 && !allFailed && (
        <p className="mt-3 text-caption text-fg-4">{t("multiplayer.servers.failed", { projects: formatList(failed.map((l) => l.name)), count: failed.length })}</p>
      )}
    </div>
  )
}

/** The clock, read again every few seconds so "updated 20 s ago" stays true. */
function useNow(every: number) {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), every)
    return () => clearInterval(id)
  }, [every])
  return now
}

/** Version and tags for the opened row, tags without repeats or "official" (line 2 says it). */
function detailLine(s: MpServerEntry): string {
  const seen = new Set<string>(["official"])
  const tags = s.tags.filter((tag) => {
    const k = tag.trim().toLowerCase()
    if (!k || seen.has(k)) return false
    seen.add(k)
    return true
  })
  return [s.version, ...tags].filter(Boolean).join(" · ")
}

/** One server: name, project and its marks, players and Join. Opens in place. */
function ServerRow({
  server: s,
  project: p,
  playable,
  open,
  toggle,
  join: start,
  streamer,
}: {
  server: MpServerEntry
  project: MpProject | undefined
  playable: boolean
  open: boolean
  toggle(): void
  join(): void
  streamer: boolean
}) {
  const t = useT()
  const line = [s.mine && t("multiplayer.servers.mine"), p?.name ?? s.project, s.official && t("multiplayer.servers.official"), s.locked && t("multiplayer.servers.locked")].filter(
    (x): x is string => !!x,
  )
  const join = (
    <Button size="sm" disabled={!playable} onClick={start}>
      {t("multiplayer.servers.join")}
    </Button>
  )
  const details = detailLine(s)
  return (
    <div>
      <div className="flex min-h-14 cursor-pointer items-center gap-4 py-2.5" onClick={toggle}>
        <button type="button" data-server onClick={toggle} aria-expanded={open} className="min-w-0 flex-1 cursor-pointer text-start">
          <div className="truncate text-body text-fg">{s.name}</div>
          <div className="mt-0.5 truncate text-caption text-fg-3">{line.join(" · ")}</div>
        </button>
        <span className="shrink-0 text-secondary text-fg-2 tabular-nums">{s.max_players === null ? s.players : `${s.players}/${s.max_players}`}</span>
        <div className="shrink-0" onClick={(e) => e.stopPropagation()}>
          {playable ? (
            join
          ) : (
            // A disabled button gets no pointer events: the tooltip sits on a wrapper.
            <Tooltip label={t("multiplayer.servers.needs", { runtimes: runtimeNames(p?.runtimes ?? []) })}>
              <span tabIndex={0} className="inline-block rounded-md">
                {join}
              </span>
            </Tooltip>
          )}
        </div>
      </div>
      {open && (
        <div className="space-y-1 pb-3 text-secondary text-fg-2">
          {s.description && <p className="line-clamp-2 max-w-[72ch]">{hideIf(streamer, s.description)}</p>}
          {details && <p className="text-caption text-fg-3">{details}</p>}
          <p dir="ltr" className="font-mono text-caption text-fg-3">
            {hideAddress(streamer, s.address)}
          </p>
        </div>
      )}
    </div>
  )
}

/** Shaped like the rows while the lists are read. */
function Skeleton() {
  return (
    <div className="mt-4 divide-y divide-line border-y border-line">
      {[0, 1, 2, 3, 4].map((i) => (
        <div key={i} className="flex min-h-14 animate-pulse items-center gap-4 py-2.5 motion-reduce:animate-none">
          <div className="flex-1 space-y-2">
            <div className="h-3.5 w-48 rounded-xs bg-fill-3" />
            <div className="h-3 w-28 rounded-xs bg-fill-2" />
          </div>
        </div>
      ))}
    </div>
  )
}
