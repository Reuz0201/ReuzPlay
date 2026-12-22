import { describe, expect, it } from 'vitest'
import { EFFORTS, mapEffort, paceFor } from './mapEffort'

/** Page frames at `fps` for `seconds` from `from` (ms), told to `effort`: what it says last, and when they end. */
function run(effort: ReturnType<typeof mapEffort>, from: number, fps: number, seconds: number) {
  let said = 0
  let now = from
  for (let i = 0; i < fps * seconds; i++) {
    now += 1000 / fps
    said = effort.tick(now)
  }
  return { said, now }
}

describe('mapEffort', () => {
  it('stays at the best while the frames come', () => {
    expect(run(mapEffort(), 0, 75, 60).said).toBe(0)
  })

  it('steps down to the least while they do not, and back up only after they have for a while', () => {
    const effort = mapEffort()
    const slow = run(effort, 0, 5, 12)
    expect(slow.said).toBe(EFFORTS.length - 1)
    const early = run(effort, slow.now, 75, 20)
    expect(early.said).toBe(EFFORTS.length - 1)
    expect(run(effort, early.now, 75, 80).said).toBe(0)
  })

  it('takes the page not being drawn for no slow frame', () => {
    const effort = mapEffort()
    let { now } = run(effort, 0, 75, 5)
    for (let i = 0; i < 10; i++) expect(effort.tick((now += 5000))).toBe(0)
  })
})

describe('paceFor', () => {
  it('follows the Frame Rate, never under the least', () => {
    expect(paceFor(60, 0)).toBe(70)
    expect(paceFor(30, 0)).toBe(35)
    expect(paceFor(30, 2)).toBe(25)
  })
})
