import { LEAST_PACE } from './frameCap'

/**
 * ReuzPlay: how much the map asks of the graphics card, which the game has first. With the game keeping the card all
 * but fully busy, the cab page got 2 to 8 frames a second while it used next to no processor (a player's RTX 4050
 * laptop, 2026-12-22): each frame waited for the card, so the map steps down until its frames come again, and back up,
 * carefully, once they have come for a while.
 */

/** What the map is drawn with, best first: the canvas's pixels to each of the page's, and the share of its pace. The
 * best is 1, not the page's own 1.5: 2.25 times fewer pixels, and most trucks' screens are drawn smaller by the game. */
export const EFFORTS = [
  { ratio: 1, pace: 1 },
  { ratio: 1, pace: 0.5 },
  { ratio: 0.75, pace: 0.5 },
] as const

/** The fewest the map is drawn a second, whatever the effort. */
const LOWEST_PACE = 25
/** How long the page's frames are counted before each decision, ms. */
const WINDOW_MS = 2000
/** Fewer page frames a second than this: a step down. At least this many: the card has room. */
const SLOW_FPS = 40
const GOOD_FPS = 48
/** A gap this long is the page not drawn at all (out of the game's view), not a slow frame, ms. */
const PAUSE_MS = 1500
/** How long frames must come well before a step up; doubled, up to the most, each time that proved too much. */
const HOLD_MS = 30_000
const MOST_HOLD_MS = 480_000
/** Slow again this soon after a step up: it was too much, ms. */
const TOO_SOON_MS = 20_000

/** The fewest the map is drawn a second, for the host's `framesPerSecond` (30 or 60) at `effort`. */
export function paceFor(framesPerSecond: number, effort: number): number {
  return Math.max(LOWEST_PACE, LEAST_PACE * (framesPerSecond / 60) * EFFORTS[effort].pace)
}

/** Follows the page's animation frames: told each, it says which of [`EFFORTS`] the map is drawn with. */
export function mapEffort(): { tick(now: number): number } {
  let effort = 0
  let previous: number | null = null
  let started = 0
  let frames = 0
  let goodSince: number | null = null
  let steppedUp = Number.NEGATIVE_INFINITY
  let hold = HOLD_MS
  return {
    tick(now) {
      if (previous === null || now - previous > PAUSE_MS) {
        started = now
        frames = 0
        goodSince = null
        previous = now
        return effort
      }
      previous = now
      frames++
      if (now - started < WINDOW_MS) return effort
      const fps = (frames * 1000) / (now - started)
      const since = started
      started = now
      frames = 0
      if (fps < SLOW_FPS) {
        goodSince = null
        if (effort < EFFORTS.length - 1) {
          if (now - steppedUp < TOO_SOON_MS) hold = Math.min(hold * 2, MOST_HOLD_MS)
          effort++
        }
      } else if (fps < GOOD_FPS) {
        goodSince = null
      } else {
        goodSince ??= since
        if (effort > 0 && now - goodSince >= hold) {
          effort--
          steppedUp = now
          goodSince = null
        }
      }
      return effort
    },
  }
}
