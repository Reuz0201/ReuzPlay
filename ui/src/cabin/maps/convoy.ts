import type { ConvoyPlayer } from '../../shared/host'
import { shownName } from './playerNames'
import { type Sample, trackAt } from './truckersmpFeed'

/**
 * ReuzPlay: the other players of the game's own multiplayer, Convoy, for the map. The host reads them from the game four
 * times a second (crates/host convoy.rs); the game moves each on once or twice a second, so each is drawn a little
 * behind, between the places read.
 */

/** How far behind (s) they're drawn, and how many places are kept of each: enough for that. */
const BEHIND = 0.8
const PLACES = 8
/** Further than this (m) from one read to the next is a jump (a ferry, a teleport), not a drive. */
const JUMP = 300

interface Followed {
  name: string
  samples: Sample[]
}

/** The players followed (`before`) with a read of them at `t` (s, the page's clock): who isn't in it is gone. */
export function withConvoy(
  before: ReadonlyMap<number, Followed>,
  players: readonly ConvoyPlayer[],
  t: number,
): Map<number, Followed> {
  return new Map(
    players.map(([id, x, z, name]) => {
      const samples = before.get(id)?.samples ?? []
      const last = samples.at(-1)
      const goesOn = last !== undefined && t > last.t && Math.hypot(x - last.x, z - last.z) <= JUMP
      return [id, { name: shownName(name), samples: [...(goesOn ? samples : []), { t, x, z }].slice(-PLACES) }]
    }),
  )
}

/** Where each is drawn at `t` (s, the page's clock), and their names. */
export function convoyAt(
  followed: ReadonlyMap<number, Followed>,
  t: number,
): { id: number; x: number; z: number; name: string }[] {
  return [...followed].map(([id, { name, samples }]) => {
    const [x, z] = trackAt(samples, t - BEHIND)
    return { id, x, z, name }
  })
}
