import { type CabSoundMessage, postToHost } from '../../shared/host'

/** The truck's speakers for a sound of the page's (crates/host cab_sound.js, run before the page's scripts). */
interface CabSound {
  speakers(list: unknown): void
  head(at: unknown): void
  outside(on: boolean, distance: number): void
  tick(): void
  rest(): void
}

declare global {
  interface Window {
    westplayCabSound?: (media: () => HTMLMediaElement | null) => CabSound
  }
}

const FILE = '/sounds/telegram.mp3'
/** The cab as told just before a message is the one to play in; one older isn't. */
const FRESH_MS = 1000

let cab: { message: CabSoundMessage; at: number } | null = null
/** The volume waiting to be tried, once the host has said the cab. */
let trying: number | null = null
let sound: { element: HTMLAudioElement; way: CabSound | null } | null = null

/** The cab as it is now (the host says so with each message, but in a menu or with the truck off). */
export function hearCab(message: CabSoundMessage): void {
  cab = { message, at: performance.now() }
  if (trying === null) return
  const level = trying
  trying = null
  // Heard from its start, even over the last try.
  sound?.element.pause()
  chime(level)
}

/** Plays the sound at `level`, to hear how loud it is (Settings › Sound). */
export function tryChime(level: number): void {
  trying = level
  postToHost({ type: 'cabSound' })
}

/** Telegram's sound for a new message at `level` (0 to 1, as the slider's place), once, from the truck's own speakers. Silent where there's no cab to hear it in. */
export function chime(level: number): void {
  const now = cab
  cab = null
  if (!now || performance.now() - now.at > FRESH_MS || level <= 0) return
  if (!sound) {
    const element = new Audio(FILE)
    const way = window.westplayCabSound?.(() => element) ?? null
    element.addEventListener('ended', () => way?.rest())
    sound = { element, way }
  }
  const { element, way } = sound
  if (!element.paused) return
  // Squared: the slider's steps are even to the ear.
  element.volume = Math.min(1, level) ** 2
  // The head first: the speakers' loudness is set from where it is.
  if (now.message.head) way?.head(now.message.head)
  way?.outside(now.message.outside, now.message.distance)
  way?.speakers(now.message.speakers)
  way?.tick()
  element.currentTime = 0
  element.play().catch(() => way?.rest())
}
