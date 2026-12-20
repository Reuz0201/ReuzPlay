import { describe, expect, it } from 'vitest'
import { budgetAnimationFrames, framesApart } from './frameBudget'

/** A window whose display runs at `hz`, its frames stepped by hand. */
function display(hz: number) {
  let waiting: FrameRequestCallback[] = []
  let now = 0
  const target = {
    requestAnimationFrame(callback: FrameRequestCallback) {
      waiting.push(callback)
      return waiting.length
    },
    cancelAnimationFrame() {},
  } as unknown as Window
  return {
    target,
    step(frames: number) {
      for (let i = 0; i < frames; i++) {
        now += 1000 / hz
        const due = waiting
        waiting = []
        due.forEach((callback) => callback(now))
      }
    },
  }
}

describe('budgetAnimationFrames', () => {
  it('runs a page at twice the host frame rate on a fast display, evenly', () => {
    const screen = display(300)
    budgetAnimationFrames(() => 30, screen.target)
    let frames = 0
    const tick = () => {
      frames++
      screen.target.requestAnimationFrame(tick)
    }
    screen.target.requestAnimationFrame(tick)
    // A few frames before the display's rate is measured: each runs till then.
    screen.step(60)
    frames = 0
    screen.step(300)
    expect(frames).toBeGreaterThanOrEqual(58)
    expect(frames).toBeLessThanOrEqual(64)
  })

  it('leaves a 60 Hz display at every frame', () => {
    expect(framesApart(1000 / 60, 30)).toBe(1)
    expect(framesApart(1000 / 144, 60)).toBe(1)
    expect(framesApart(1000 / 300, 60)).toBe(2)
  })

  it('runs every callback once, and not a cancelled one', () => {
    const screen = display(300)
    budgetAnimationFrames(() => 30, screen.target)
    const ran: string[] = []
    screen.target.requestAnimationFrame(() => ran.push('a'))
    const b = screen.target.requestAnimationFrame(() => ran.push('b'))
    screen.target.requestAnimationFrame(() => ran.push('c'))
    screen.target.cancelAnimationFrame(b)
    screen.step(20)
    expect(ran).toEqual(['a', 'c'])
  })
})
