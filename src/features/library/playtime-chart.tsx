import { useMemo, useState } from "react"
import { Segmented } from "@/components/ui/segmented"
import { getLocale, useT } from "@/i18n"
import { formatPlayed, playBuckets } from "@/lib/playtime"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"

type Span = "days" | "weeks"

/** The days or weeks the chart reaches back: what the launcher keeps (84 days) in bars. */
const SPANS: Record<Span, { days: number; count: number }> = {
  days: { days: 1, count: 14 },
  weeks: { days: 7, count: 12 },
}

/** How much a project was played in each of the last days or weeks, from the hour-by-hour log the launcher keeps. */
export function PlaytimeChart({ project: p }: { project: Project }) {
  const t = useT()
  const [span, setSpan] = useState<Span>("days")
  const { days, count } = SPANS[span]
  const bars = useMemo(() => playBuckets(p.play_hours, days, count), [p.play_hours, days, count])
  // Nothing logged yet (a project played only before the log was kept): the total says it all.
  if (p.play_hours.length === 0) return null
  const date = new Intl.DateTimeFormat(getLocale(), { day: "numeric", month: "short" })
  const most = Math.max(1, ...bars.map((b) => b.seconds))
  const total = bars.reduce((sum, b) => sum + b.seconds, 0)
  const summary = t(span === "days" ? "library.playtime.summaryDays" : "library.playtime.summaryWeeks", { time: formatPlayed(total) })
  const range = (b: (typeof bars)[number]) => (days === 1 ? date.format(b.from) : `${date.format(b.from)} – ${date.format(b.to)}`)
  return (
    <section>
      <div className="flex items-center justify-between gap-3">
        <h3 className="text-lead font-semibold text-fg">{t("library.playtime.title")}</h3>
        <Segmented
          label={t("library.playtime.title")}
          size="sm"
          value={span}
          options={[
            { value: "days", label: t("library.playtime.days") },
            { value: "weeks", label: t("library.playtime.weeks") },
          ]}
          onChange={(v) => setSpan(v === "weeks" ? "weeks" : "days")}
        />
      </div>
      <p className="mt-1 text-body text-fg-3">{summary}</p>
      <ul role="img" aria-label={summary} dir="ltr" className="mt-4 flex h-24 max-w-[68ch] items-end gap-1">
        {bars.map((b) => (
          <li key={b.from.getTime()} title={`${range(b)} · ${formatPlayed(b.seconds)}`} className="group flex h-full min-w-0 flex-1 items-end">
            <span
              className={cn("block w-full rounded-t-[3px] transition-colors", b.seconds > 0 ? "bg-accent/70 group-hover:bg-accent" : "bg-fill-2")}
              style={{ height: b.seconds > 0 ? `${Math.max(4, (b.seconds / most) * 100)}%` : "2px" }}
            />
          </li>
        ))}
      </ul>
      <div dir="ltr" className="mt-1.5 flex max-w-[68ch] justify-between text-caption text-fg-3 tabular-nums">
        <span>{date.format(bars[0].from)}</span>
        <span>{t("library.playtime.today")}</span>
      </div>
      <p className="mt-2 max-w-[68ch] text-caption text-fg-3">{t("library.playtime.note")}</p>
    </section>
  )
}
