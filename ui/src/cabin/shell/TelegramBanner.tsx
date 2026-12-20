import { telegramLines, useTelegram } from '../state/telegram'
import './telegramBanner.css'

/**
 * Telegram messages that came in (crates/telegram): glass banners at the top of the screen, the newest on top, one
 * for each chat that wrote (with how many it sent), as CarPlay shows messages, for a few seconds each
 * (state/telegram.ts). Which chats, and whether the words show, is the player's choice in the companion.
 */
export function TelegramBanner() {
  const entries = useTelegram((state) => state.entries)
  return (
    <div className="telegram-banner" aria-live="polite">
      {entries.map(({ notice, count }) => {
        const lines = telegramLines(notice)
        return (
          <div className="telegram-banner-pill glass" key={`${notice.kind}:${notice.chat}`}>
            <span className="telegram-banner-icon" aria-hidden>
              {Array.from(notice.chat.trim())[0]?.toUpperCase() ?? '✈'}
            </span>
            <span className="telegram-banner-text">
              <b>{lines.title}</b>
              <span>{lines.body}</span>
            </span>
            {count > 1 && <span className="telegram-banner-count">{count}</span>}
          </div>
        )
      })}
    </div>
  )
}
