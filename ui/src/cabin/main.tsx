import '@fontsource-variable/instrument-sans'
import '@fontsource-variable/inter'
// The YouTube app's type, as YouTube's own.
import '@fontsource-variable/roboto'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { CabinApp } from './CabinApp'
import { installDemo } from './demo'
import { Recovery } from './shell/Recovery'
import { useCabin, useLive } from './state/store'
import { budgetAnimationFrames } from './state/frameBudget'
import { showTelegram } from './state/telegram'
import { receiveTelegramApp } from './state/telegramApp'
import './shell/shell.css'
import './shell/liquidGlass.css'
import './shell/apple.css'
// ReuzPlay's own look over all of the above: imported last.
import './shell/reuzplay.css'

// Development builds expose the stores for console debugging and browser previews (`westplay.cabin`; `westplay.telegram({...})` shows a Telegram banner).
if (import.meta.env.DEV) {
  Object.assign(window, { westplay: { cabin: useCabin, live: useLive, telegram: showTelegram, telegramApp: receiveTelegramApp } })
}

installDemo()
// ReuzPlay: the page's animation frames at most twice the player's Frame Rate (state/frameBudget.ts).
budgetAnimationFrames(() => useCabin.getState().frameRate)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Recovery>
      <CabinApp />
    </Recovery>
  </StrictMode>,
)
