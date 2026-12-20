import { beforeAll, describe, expect, it } from "vitest"
import { setLocale } from "@/i18n"
import { formatPlayed, playBuckets } from "./playtime"

/** The launcher's hour number of a moment on the wall clock. */
const hourOf = (y: number, mo: number, d: number, h: number) => Math.floor(new Date(y, mo, d, h, 30).getTime() / 3_600_000)

describe("playBuckets", () => {
  const now = new Date(2026, 11, 20, 14, 0) // 20 December 2026, 14:00 local

  it("puts each hour in the player's own day, newest last", () => {
    const bars = playBuckets(
      [
        [hourOf(2026, 11, 20, 13), 600], // today
        [hourOf(2026, 11, 20, 1), 300], // today, early
        [hourOf(2026, 11, 19, 23), 1200], // yesterday, late evening
        [hourOf(2026, 11, 7, 20), 60], // 13 days ago: the first of 14 bars
      ],
      1,
      14,
      now,
    )
    expect(bars).toHaveLength(14)
    expect(bars[13].seconds).toBe(900)
    expect(bars[12].seconds).toBe(1200)
    expect(bars[0].seconds).toBe(60)
    expect(bars[0].from.getDate()).toBe(7)
    expect(bars[13].from.getDate()).toBe(20)
    expect(bars.reduce((sum, b) => sum + b.seconds, 0)).toBe(2160)
  })

  it("leaves out what is older than the bars or still to come", () => {
    const bars = playBuckets(
      [
        [hourOf(2026, 11, 6, 20), 999], // 14 days ago: one day too old
        [hourOf(2026, 11, 21, 20), 999], // tomorrow
      ],
      1,
      14,
      now,
    )
    expect(bars.every((b) => b.seconds === 0)).toBe(true)
  })

  it("makes weeks of seven days ending today", () => {
    const bars = playBuckets(
      [
        [hourOf(2026, 11, 20, 10), 100], // this week
        [hourOf(2026, 11, 14, 10), 200], // 6 days ago: still this week
        [hourOf(2026, 11, 13, 10), 400], // 7 days ago: last week
        [hourOf(2026, 8, 30, 10), 800], // 81 days ago: the first of 12 weeks
      ],
      7,
      12,
      now,
    )
    expect(bars).toHaveLength(12)
    expect(bars[11].seconds).toBe(300)
    expect(bars[10].seconds).toBe(400)
    expect(bars[0].seconds).toBe(800)
    // Each week is seven whole days, and they follow one another.
    expect(bars[11].from.getDate()).toBe(14)
    expect(bars[11].to.getDate()).toBe(20)
    expect(bars[10].to.getDate()).toBe(13)
  })

  it("counts days by the calendar across a clock change", () => {
    // 29 March 2026 has 23 hours in much of Europe: the bars must still be one per date.
    const bars = playBuckets([], 1, 14, new Date(2026, 2, 30, 12, 0))
    expect(bars.map((b) => b.from.getDate())).toEqual([17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30])
  })
})

describe("formatPlayed", () => {
  beforeAll(() => setLocale("en"))

  it("writes hours and minutes, and under a minute as less than one", () => {
    expect(formatPlayed(0)).toBe("0m")
    expect(formatPlayed(20)).toBe("<1m")
    expect(formatPlayed(45 * 60)).toBe("45m")
    expect(formatPlayed(3600)).toBe("1h")
    expect(formatPlayed(4500)).toBe("1h 15m")
  })
})
