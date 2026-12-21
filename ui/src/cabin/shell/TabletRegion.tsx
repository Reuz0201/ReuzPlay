import { type CSSProperties, useEffect, useState } from 'react'
import { AppContent } from '../apps/AppScreen'
import { Dashboard } from '../dashboard/Dashboard'
import { APPS } from '../state/apps'
import { useAppIcon, useLook } from '../state/hooks'
import { onMainScreen, type TabletApp } from '../state/regions'
import { pageHeight } from '../state/screen'
import { useCabin } from '../state/store'
import { useScreensText, useText } from '../state/text'
import { Wallpaper } from './Wallpaper'
import './tabletRegion.css'

/**
 * ReuzPlay: a tablet's own app (Settings › Screens), in its part of the page (`index`, from 1: the main screen's is
 * the first), the part the host captures for it (state/regions.ts). Full size, nothing round it: no sidebar, no
 * keyboard, no cursor (the tablets only show). Laid out in the tablet's shape (its glass's, `pageHeight('tablet')`)
 * and squeezed into the page's height, as the host squeezes the page into the frame: the game stretches it back on
 * the tablet's glass.
 */
export function TabletRegion({ app, index }: { app: TabletApp; index: number }) {
  const { appearance, wallpaperSrc } = useLook()
  const route = useCabin((state) => state.navigation.route)
  const tall = pageHeight('tablet')
  const squeeze = usePageHeight() / tall
  const style = {
    left: `calc(100vw / var(--regions) * ${index})`,
    height: tall,
    transform: `scaleY(${squeeze})`,
  } as CSSProperties
  return (
    <div className="tablet-region" style={style} aria-hidden>
      <div className={`shell appearance-${appearance}`}>
        <div className="carplay">
          <Wallpaper src={wallpaperSrc} />
          <div className="carplay-content">
            <div className="screen-slot">
              {onMainScreen(app, route) && app !== 'dashboard' ? (
                <OnMainScreen app={app} />
              ) : (
                <RegionContent app={app} />
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  )
}

function RegionContent({ app }: { app: TabletApp }) {
  if (app === 'dashboard') return <Dashboard />
  return (
    <div className="screen app-window">
      <AppContent app={app} />
    </div>
  )
}

/** A player's app open on the main screen: drawn there, not here too (each drives a web player of the host's). */
function OnMainScreen({ app }: { app: Exclude<TabletApp, 'dashboard'> }) {
  const text = useText()
  const words = useScreensText()
  const icon = useAppIcon(APPS[app].icon)
  return (
    <div className="screen app-window">
      <section className="app-panel not-built" aria-label={text.apps[app]}>
        <img src={icon} alt="" />
        <div className="name">{text.apps[app]}</div>
        <div className="note">{words.onMainScreen}</div>
      </section>
    </div>
  )
}

/** The page's height (its CSS pixels), as it changes. */
function usePageHeight(): number {
  const [height, setHeight] = useState(() => window.innerHeight)
  useEffect(() => {
    const resized = () => setHeight(window.innerHeight)
    window.addEventListener('resize', resized)
    return () => window.removeEventListener('resize', resized)
  }, [])
  return height
}
