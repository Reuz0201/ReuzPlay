import { displayClock } from '../maps/frameCap'

/**
 * ReuzPlay: the cab page's animation frames, at most twice the frames a second the host hands the game (the
 * player's Frame Rate: 30 or 60), evenly every few of the display's. Chromium runs `requestAnimationFrame` at the
 * monitor's rate (a player's 300 Hz monitor: 300 a second, 2026-12-20), and each frame something moves in is one
 * more for it to draw on the game's GPU, though the game gets 30 or 60 of them. Twice the host's rate, not the same:
 * drawn evenly more often than the host takes them, each frame it takes is a new one (maps/frameCap.ts).
 *
 * Every callback asked for runs at the next frame due, in order, with that frame's time, as the browser's own do.
 */
export function budgetAnimationFrames(framesPerSecond: () => number, target: Window = window): void {
  const native = target.requestAnimationFrame.bind(target)
  let queue = new Map<number, FrameRequestCallback>()
  let nextId = 1
  let pending = false
  let last = Number.NEGATIVE_INFINITY
  const clock = displayClock()
  const schedule = () => {
    if (pending) return
    pending = true
    native(run)
  }
  const run = (now: number) => {
    pending = false
    const frameMs = clock.tick(now)
    if (!frameDue(now, last, frameMs, framesPerSecond())) {
      schedule()
      return
    }
    last = now
    const callbacks = queue
    queue = new Map()
    callbacks.forEach((callback) => {
      try {
        callback(now)
      } catch (error) {
        // As the browser does: the others run, the error is reported.
        setTimeout(() => {
          throw error
        })
      }
    })
  }
  target.requestAnimationFrame = (callback: FrameRequestCallback) => {
    const id = nextId++
    queue.set(id, callback)
    schedule()
    return id
  }
  target.cancelAnimationFrame = (id: number) => {
    queue.delete(id)
  }
}

/** How many display frames of `frameMs` apart the page's frames are, for the host's `framesPerSecond`. */
export function framesApart(frameMs: number, framesPerSecond: number): number {
  // A little over: 300 Hz measured as 299.99 is still every 5th frame.
  return Math.max(1, Math.floor(1000 / frameMs / (2 * framesPerSecond) + 0.01))
}

/** Whether the display frame at `now` is one the page's animation frames run on, the last at `last` (half a frame
 * early is in time: a frame's timing wavers). After a pause, at once. */
export function frameDue(now: number, last: number, frameMs: number, framesPerSecond: number): boolean {
  return now - last >= (framesApart(frameMs, framesPerSecond) - 0.5) * frameMs
}
