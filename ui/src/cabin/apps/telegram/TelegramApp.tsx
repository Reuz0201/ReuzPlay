import { type ReactNode, useEffect, useLayoutEffect, useRef } from 'react'
import type { TelegramChat, TelegramMessage } from '../../../shared/host'
import { useCabin } from '../../state/store'
import { telegramLines } from '../../state/telegram'
import {
  closeTelegramChat,
  openTelegramChat,
  refreshTelegram,
  sentAt,
  telegramWords,
  useTelegramApp,
  watchTelegram,
} from '../../state/telegramApp'
import { useLanguage, useText } from '../../state/text'
import { ChevronGlyph } from '../settings/glyphs'
import './telegram.css'

/**
 * The Telegram app: the latest chats, and a chat's latest messages, large enough to read from the driver's seat. Only
 * to read: nothing is sent, and opening a chat doesn't mark it as seen.
 */
export function TelegramApp() {
  const text = useText()
  const open = useTelegramApp((state) => state.open)
  const chat = useTelegramApp((state) => state.chats?.find((each) => each.id === state.open) ?? null)
  useEffect(watchTelegram, [])
  return (
    <section className="app-panel telegram-app" aria-label={text.apps.telegram}>
      {open !== null ? <Messages key={open} id={open} chat={chat} /> : <Chats />}
    </section>
  )
}

function useWords() {
  return telegramWords(useLanguage())
}

/** What's instead of a list that isn't here. */
function Missing({ empty }: { empty: string | null }) {
  const words = useWords()
  const status = useTelegramApp((state) => state.status)
  const failed = useTelegramApp((state) => state.failed)
  if (status === 'off') {
    return (
      <Note>
        <b>{words.signIn}</b>
        {words.signInNote}
      </Note>
    )
  }
  if (empty !== null) return <Note>{empty}</Note>
  if (failed) {
    return (
      <Note>
        <b>{words.failed}</b>
        <button type="button" className="tg-retry" onClick={refreshTelegram}>
          {words.retry}
        </button>
      </Note>
    )
  }
  return <Note>{status === 'connecting' ? words.connecting : words.loading}</Note>
}

function Note({ children }: { children: ReactNode }) {
  return <div className="tg-note">{children}</div>
}

function Chats() {
  const text = useText()
  const words = useWords()
  const chats = useTelegramApp((state) => state.chats)
  return (
    <>
      <h1 className="tg-title">{text.apps.telegram}</h1>
      {chats && chats.length > 0 ? (
        <div className="tg-scroll">
          {chats.map((chat) => (
            <ChatRow key={chat.id} chat={chat} />
          ))}
        </div>
      ) : (
        <Missing empty={chats ? words.noChats : null} />
      )}
    </>
  )
}

function chatName(chat: TelegramChat, words: ReturnType<typeof telegramWords>): string {
  return chat.saved ? words.saved : chat.name || 'Telegram'
}

function ChatRow({ chat }: { chat: TelegramChat }) {
  const { locale } = useText()
  const language = useLanguage()
  const words = useWords()
  const hours24 = useCabin((state) => state.hours24)
  const { last } = chat
  const who = !last || chat.saved || chat.kind === 'channel' ? null : last.mine ? words.you : last.sender
  return (
    <button type="button" className="tg-chat" onClick={() => openTelegramChat(chat.id)}>
      <Avatar chat={chat} />
      <span className="tg-chat-text">
        <span className="tg-chat-line">
          <b>{chatName(chat, words)}</b>
          {last && <time>{sentAt(last.at, locale, hours24)}</time>}
        </span>
        <span className="tg-chat-line">
          <span className="tg-chat-last">
            {last && who && <i>{who}: </i>}
            {last && telegramLines({ ...last, chat: '', sender: null }, language).body}
          </span>
          {chat.unread > 0 && <span className="tg-unread">{chat.unread > 999 ? '999+' : chat.unread}</span>}
        </span>
      </span>
    </button>
  )
}

function Avatar({ chat }: { chat: TelegramChat }) {
  const src = useTelegramApp((state) => state.avatars[chat.id])
  const name = chatName(chat, useWords())
  if (src) return <img className="tg-avatar" src={src} alt="" />
  return (
    <span className="tg-avatar" aria-hidden>
      {Array.from(name.replace(/^@/, ''))[0]?.toUpperCase()}
    </span>
  )
}

function Messages({ id, chat }: { id: string; chat: TelegramChat | null }) {
  const words = useWords()
  const messages = useTelegramApp((state) => state.messages)
  const scroll = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLDivElement>(null)
  // The newest at the bottom, kept there as messages and pictures come, unless the player has scrolled up.
  const atEnd = useRef(true)
  const here = messages !== null && messages.length > 0
  useLayoutEffect(() => {
    const [view, content] = [scroll.current, list.current]
    if (!view || !content) return
    const toEnd = () => {
      if (atEnd.current) view.scrollTop = view.scrollHeight
    }
    toEnd()
    const grown = new ResizeObserver(toEnd)
    grown.observe(content)
    return () => grown.disconnect()
  }, [here])
  return (
    <>
      <header className="tg-bar">
        <button type="button" className="tg-back" aria-label={words.back} onClick={closeTelegramChat}>
          <ChevronGlyph back />
        </button>
        {chat && <Avatar chat={chat} />}
        <h1>{chat && chatName(chat, words)}</h1>
      </header>
      {!here ? (
        <Missing empty={messages ? words.noMessages : null} />
      ) : messages.every((message) => message.hidden) ? (
        <Note>{words.hidden}</Note>
      ) : (
        <div
          ref={scroll}
          className="tg-scroll tg-messages"
          onScroll={({ currentTarget: view }) => {
            atEnd.current = view.scrollHeight - view.clientHeight - view.scrollTop < 40
          }}
        >
          <div ref={list}>
            {messages.map((message, i) => (
              <Bubble
                key={`${id}:${message.id}`}
                message={message}
                // In a group, who wrote it, over the first of theirs.
                named={message.sender !== null && messages[i - 1]?.sender !== message.sender}
              />
            ))}
          </div>
        </div>
      )}
    </>
  )
}

function Bubble({ message, named }: { message: TelegramMessage; named: boolean }) {
  const { locale } = useText()
  const language = useLanguage()
  const hours24 = useCabin((state) => state.hours24)
  const picture = useTelegramApp((state) => state.pictures[message.id])
  const said = { ...message, chat: '', sender: null }
  const words = message.text ? telegramLines(said, language) : null
  // What was sent, in words, where it can't be seen.
  const sent = message.attachment && !picture ? telegramLines({ ...said, text: null }, language) : null
  const kind = message.attachment?.kind
  const bare = !message.text && (sent?.large || words?.large || (picture && kind === 'sticker'))
  return (
    <div className={`tg-bubble${message.mine ? ' mine' : ''}${bare ? ' bare' : ''}`}>
      {named && <b>{message.sender}</b>}
      {picture && (
        <img className={kind === 'videoNote' ? 'tg-picture round' : 'tg-picture'} src={picture.src} alt="" />
      )}
      {sent && <p className={sent.large ? 'large' : undefined}>{sent.body}</p>}
      {words && <p className={words.large ? 'large' : undefined}>{words.body}</p>}
      <time>{sentAt(message.at, locale, hours24)}</time>
    </div>
  )
}
