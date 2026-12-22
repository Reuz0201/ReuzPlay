import { describe, expect, it } from 'vitest'
import { isReleasedApp, RELEASED_APP_IDS } from './apps'

describe('the apps this release has', () => {
  it('leaves Podcasts for a later release, keeping Home’s order', () => {
    expect(RELEASED_APP_IDS).toEqual([
      'maps',
      'music',
      'spotify',
      'youtube',
      'youtubeMusic',
      'safari',
      'telegram',
      'calendar',
      'weather',
      'settings',
    ])
  })

  it('opens none of the later ones from a saved screen or recent', () => {
    expect(isReleasedApp('podcasts')).toBe(false)
    // Taken out of ReuzPlay: a screen or recent saved with one doesn't open it.
    for (const gone of ['player', 'phone', 'messages']) expect(isReleasedApp(gone)).toBe(false)
    expect(isReleasedApp('calendar')).toBe(true)
    expect(isReleasedApp('nonsense')).toBe(false)
  })
})
