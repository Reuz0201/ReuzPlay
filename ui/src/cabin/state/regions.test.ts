import { describe, expect, it } from 'vitest'
import { isTabletApp, onMainScreen, previewRegions, toRegionApps, toTabletChoices } from './regions'

describe('the tablets’ own apps', () => {
  it('keeps only the apps a tablet can show, the main screen’s picture otherwise', () => {
    expect(toTabletChoices(['spotify', 'weather'])).toEqual(['spotify', 'weather'])
    expect(toTabletChoices([null, 'dashboard'])).toEqual([null, 'dashboard'])
    // Kept by another version, or edited: Safari and Settings take presses, a tablet takes none.
    expect(toTabletChoices(['safari', 'settings'])).toEqual([null, null])
    expect(toTabletChoices('maps')).toEqual([null, null])
    expect(toTabletChoices(undefined)).toEqual([null, null])
    expect(isTabletApp('calendar')).toBe(true)
    expect(isTabletApp('youtube')).toBe(false)
  })

  it('draws the host’s parts it knows, in order', () => {
    expect(toRegionApps(['weather', 'spotify'])).toEqual(['weather', 'spotify'])
    expect(toRegionApps(['weather', 'podcasts'])).toEqual(['weather'])
    expect(toRegionApps(null)).toEqual([])
  })

  it('says a player is on the main screen while it’s open there', () => {
    const spotify = { kind: 'app', app: 'spotify' } as const
    expect(onMainScreen('spotify', spotify)).toBe(true)
    expect(onMainScreen('music', spotify)).toBe(false)
    // Maps, the Dashboard and the rest are drawn twice well enough.
    expect(onMainScreen('maps', { kind: 'app', app: 'maps' })).toBe(false)
    expect(onMainScreen('dashboard', { kind: 'dashboard' })).toBe(false)
    expect(onMainScreen('spotify', { kind: 'home' })).toBe(false)
  })

  it('takes a browser preview’s parts from the address', () => {
    expect(previewRegions('?regions=weather,spotify')).toEqual(['weather', 'spotify'])
    expect(previewRegions('?regions=weather,maps,calendar')).toEqual(['weather', 'maps'])
    expect(previewRegions('?layout=tablet')).toEqual([])
  })
})
