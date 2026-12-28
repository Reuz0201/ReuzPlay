import { describe, expect, it } from 'vitest'
import appleMusic from '../../crates/host/src/apple_music.js?raw'
import appleMusicSignIn from '../../crates/host/src/apple_music_sign_in.js?raw'
import cabSound from '../../crates/host/src/cab_sound.js?raw'
import spotify from '../../crates/host/src/spotify.js?raw'
import youtube from '../../crates/host/src/youtube.js?raw'
import youtubeMusic from '../../crates/host/src/youtube_music.js?raw'

/**
 * The scripts the host runs in the players' pages (crates/host/src), each as the host puts it in: the truck
 * speakers' script first, then the player's own, one script. One that doesn't compile does nothing at all (the
 * player never answers), so each is compiled here, never run.
 */
const AS_RUN: Record<string, string[]> = {
  YouTube: [cabSound, youtube],
  'Apple Music': [cabSound, appleMusic],
  'YouTube Music': [cabSound, youtubeMusic],
  Spotify: [cabSound, spotify],
  "Apple Music's sign-in": [appleMusicSignIn],
}

describe("the players' page scripts", () => {
  for (const [player, parts] of Object.entries(AS_RUN)) {
    it(`compile for ${player}`, () => {
      expect(() => new Function(parts.join('\n'))).not.toThrow()
    })
  }
})

it('ducks music in reverse and restores the current EQ trim', () => {
  const values: number[] = []
  class Node {
    gain = { setValueAtTime: (v: number) => values.push(v), setTargetAtTime: (v: number) => values.push(v) }
    connect() {
      return this
    }
    disconnect() {}
  }
  class Context {
    currentTime = 0
    listener = new Proxy({}, { get: () => ({ setTargetAtTime() {}, setValueAtTime() {} }) })
    createMediaElementSource() {
      return new Node()
    }
  }
  const page = {
    westplayCabSound: (_media: () => object) => ({ head: (_v: object) => {}, equalizer: (_v: object) => {} }),
  }
  new Function('window', 'AudioContext', 'GainNode', 'BiquadFilterNode', 'AnalyserNode', cabSound)(
    page,
    Context,
    Node,
    Node,
    Node,
  )
  const media = {}
  const sound = page.westplayCabSound(() => media)
  const position = { x: 0, y: 0, z: 0, pitch: 0, heading: 0 }
  sound.head({ ...position, reversing: true })
  expect(values.at(-1)).toBe(0.25)
  sound.equalizer({ bass: 6 })
  expect(values.at(-1)).toBeCloseTo(0.25 * 10 ** (-6 / 20))
  sound.head(position)
  expect(values.at(-1)).toBeCloseTo(10 ** (-6 / 20))
})
