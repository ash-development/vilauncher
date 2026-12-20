import { formatNumber } from "@/i18n"

/** The launcher keeps playtime by UTC hour (src-tauri/src/play_stats.rs); this groups it into the player's own days. */
export type PlayHours = readonly (readonly [number, number])[]

/** One bar of the playtime chart: a run of whole local days (`from` to `to`, both included) and the seconds played in it. */
export type PlayBucket = { from: Date; to: Date; seconds: number }

const DAY_MS = 86_400_000
const HOUR_MS = 3_600_000

/** A date's number of the day by the wall clock (days since 1970 as written on the calendar), so a day with 23 or 25 hours is still one. */
const dayNumber = (d: Date) => Math.floor(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / DAY_MS)

/** The local date of a day number. */
const dayDate = (n: number) => {
  const u = new Date(n * DAY_MS)
  return new Date(u.getUTCFullYear(), u.getUTCMonth(), u.getUTCDate())
}

/**
 * `count` bars of `days` days each, the last ending today, oldest first. Hours before the first bar
 * or in the future are left out.
 */
export function playBuckets(hours: PlayHours, days: number, count: number, now: Date = new Date()): PlayBucket[] {
  const today = dayNumber(now)
  const seconds = new Array<number>(count).fill(0)
  for (const [hour, played] of hours) {
    const back = today - dayNumber(new Date(hour * HOUR_MS))
    if (back < 0 || back >= days * count) continue
    seconds[count - 1 - Math.floor(back / days)] += played
  }
  return seconds.map((s, i) => {
    const last = today - (count - 1 - i) * days
    return { from: dayDate(last - days + 1), to: dayDate(last), seconds: s }
  })
}

/** A time played in the player's language: "1h 15m", "45m", "<1m" for under a minute, "0m" for none. */
export function formatPlayed(seconds: number): string {
  const unit = (value: number, name: "hour" | "minute") => formatNumber(value, { style: "unit", unit: name, unitDisplay: "narrow" })
  if (seconds <= 0) return unit(0, "minute")
  const minutes = Math.round(seconds / 60)
  if (minutes < 1) return `<${unit(1, "minute")}`
  const h = Math.floor(minutes / 60)
  const m = minutes % 60
  if (h === 0) return unit(m, "minute")
  return m === 0 ? unit(h, "hour") : `${unit(h, "hour")} ${unit(m, "minute")}`
}
