import { useEffect, useRef, useState } from 'react'
import type { TelegramAttachment } from '../../shared/host'
import { type TelegramEntry, telegramLines, useTelegram } from '../state/telegram'
import { useLanguage } from '../state/text'
import './telegramBanner.css'

/**
 * Telegram messages that came in (crates/telegram): large glass banners at the top of the screen, the newest on top,
 * one for each chat that wrote (with how many it sent), for a while each (state/telegram.ts). Always the name on top,
 * and under it the words, or the emoji, sticker, GIF or picture itself. Which chats, and whether what's written shows,
 * is the player's choice in the companion.
 */
export function TelegramBanner() {
  const entries = useTelegram((state) => state.entries)
  return (
    <div className="telegram-banner" aria-live="polite">
      {entries.map((entry) => (
        <Pill key={`${entry.notice.kind}:${entry.notice.chat}`} entry={entry} />
      ))}
    </div>
  )
}

function Pill({ entry: { notice, count } }: { entry: TelegramEntry }) {
  const lines = telegramLines(notice, useLanguage())
  const picture = notice.attachment?.picture ?? null
  return (
    <div className="telegram-banner-pill glass">
      {notice.avatar ? (
        <img className="telegram-banner-icon" src={notice.avatar} alt="" />
      ) : (
        <span className="telegram-banner-icon" aria-hidden>
          {Array.from(lines.name.replace(/^@/, ''))[0]?.toUpperCase()}
        </span>
      )}
      <div className="telegram-banner-text">
        <div className="telegram-banner-head">
          <b>{lines.name}</b>
          {lines.chat && <span>{lines.chat}</span>}
        </div>
        <div className="telegram-banner-body">
          {picture && <Picture key={picture.src} attachment={notice.attachment!} picture={picture} />}
          {lines.body && <p className={lines.large ? 'large' : undefined}>{lines.body}</p>}
        </div>
      </div>
      {count > 1 && <span className="telegram-banner-count">{count}</span>}
    </div>
  )
}

type Shown = NonNullable<TelegramAttachment['picture']>

/** The sticker, GIF or picture; its emoji should it not play. */
function Picture({ attachment, picture }: { attachment: TelegramAttachment; picture: Shown }) {
  const [failed, setFailed] = useState(false)
  const fail = () => setFailed(true)
  const bare = attachment.kind === 'sticker'
  const className = `telegram-banner-picture${bare ? ' bare' : ''}${attachment.kind === 'videoNote' ? ' round' : ''}`
  if (failed) return attachment.emoji ? <p className="large">{attachment.emoji}</p> : null
  if (picture.format === 'lottie') return <Animated className={className} src={picture.src} fail={fail} />
  if (picture.format === 'video') {
    return <video className={className} src={picture.src} autoPlay loop muted playsInline onError={fail} />
  }
  return <img className={className} src={picture.src} alt="" onError={fail} />
}

/** An animated sticker: Lottie, gzipped (Telegram's .tgs). Its player is loaded with the first one. */
function Animated({ className, src, fail }: { className: string; src: string; fail(): void }) {
  const box = useRef<HTMLDivElement>(null)
  const failed = useRef(fail)
  useEffect(() => {
    let gone = false
    let stop = () => {}
    const play = async () => {
      const [{ default: lottie }, packed] = await Promise.all([
        import('lottie-web/build/player/lottie_light'),
        fetch(src),
      ])
      const plain = packed.body!.pipeThrough(new DecompressionStream('gzip'))
      const animationData: unknown = await new Response(plain).json()
      if (gone || !box.current) return
      const animation = lottie.loadAnimation({
        container: box.current,
        renderer: 'svg',
        loop: true,
        autoplay: true,
        animationData,
      })
      stop = () => animation.destroy()
    }
    play().catch(() => !gone && failed.current())
    return () => {
      gone = true
      stop()
    }
  }, [src])
  return <div ref={box} className={className} />
}
