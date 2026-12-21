import type { Route } from './navigation'

/**
 * ReuzPlay: the cab's other screens (Settings › Screens). Monitor 1 is the truck's own screen, with ReuzPlay as ever;
 * Tablet 1 the hanging tablet, Tablet 2 the one standing on the dashboard. Each tablet shows the main screen's picture
 * (as before), or an app of its own, full size, view only. The host lays the page out wider for those, a part each
 * beside the main screen's (crates/host lib.rs `place_regions`), and says which app is in each part
 * (`screenRegions`): the page draws them there (shell/TabletRegion.tsx).
 */

/** The apps a tablet may show on its own: those that stand alone with nothing to press. */
export const TABLET_APPS = ['maps', 'dashboard', 'spotify', 'music', 'youtubeMusic', 'weather', 'calendar'] as const
export type TabletApp = (typeof TABLET_APPS)[number]

/** A tablet's choice: an app of its own, or `null`, the main screen's picture. */
export type TabletChoice = TabletApp | null

/** Tablet 1's and Tablet 2's choices. */
export type TabletChoices = [TabletChoice, TabletChoice]

export const SAME_AS_MAIN: TabletChoices = [null, null]

export function isTabletApp(value: unknown): value is TabletApp {
  return typeof value === 'string' && (TABLET_APPS as readonly string[]).includes(value)
}

/** The tablets' choices as kept or told (anything else, the main screen's picture). */
export function toTabletChoices(value: unknown): TabletChoices {
  const list = Array.isArray(value) ? value : []
  return [isTabletApp(list[0]) ? list[0] : null, isTabletApp(list[1]) ? list[1] : null]
}

/** The apps in the frame's parts after the main screen's, as the host told them (one it doesn't know: left out). */
export function toRegionApps(value: unknown): TabletApp[] {
  return Array.isArray(value) ? value.filter(isTabletApp) : []
}

/** The players: drawn once, their app on one screen at a time (each drives a web player of the host's). */
const PLAYERS: ReadonlySet<TabletApp> = new Set<TabletApp>(['spotify', 'music', 'youtubeMusic'])

/** Whether a tablet's app is open on the main screen (`route`) and, a player, can't be drawn there too: the tablet then
 * says it's on the main screen. */
export function onMainScreen(app: TabletApp, route: Route): boolean {
  return PLAYERS.has(app) && route.kind === 'app' && route.app === app
}

/** In a browser, `?regions=weather,spotify` stands in for the host's parts (the page as the host lays it out). */
export function previewRegions(search: string): TabletApp[] {
  const regions = new URLSearchParams(search).get('regions')
  return regions ? toRegionApps(regions.split(',')).slice(0, 2) : []
}
