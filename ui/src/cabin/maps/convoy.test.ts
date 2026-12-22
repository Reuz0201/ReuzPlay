import { describe, expect, it } from 'vitest'
import { convoyAt, withConvoy } from './convoy'

describe("Convoy's players", () => {
  it('are drawn a little behind, between the places read, by their names', () => {
    let followed = withConvoy(new Map(), [[1, 100, 200, ' friend ']], 10)
    followed = withConvoy(followed, [[1, 110, 200, 'friend']], 11)
    expect(convoyAt(followed, 11.3)).toEqual([{ id: 1, x: expect.closeTo(105), z: 200, name: 'friend' }])
    expect(convoyAt(followed, 20)).toEqual([{ id: 1, x: 110, z: 200, name: 'friend' }])
  })

  it('jump at once when they do in the game, and go as they leave', () => {
    let followed = withConvoy(new Map(), [[1, 0, 0, 'friend']], 10)
    followed = withConvoy(followed, [[1, 5000, 0, 'friend']], 10.25)
    expect(convoyAt(followed, 10.3)[0].x).toBe(5000)
    expect(withConvoy(followed, [], 11).size).toBe(0)
  })
})
