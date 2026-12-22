import { create } from 'zustand'
import type { TelegramAttachment, TelegramNotice } from '../../shared/host'

/** How long a short message stays on the screen, and the longest any does. */
export const TELEGRAM_SHOWN_MS = 9000
export const TELEGRAM_LONGEST_MS = 16000
/** How many chats are shown at once: the newest, each once. They're large: more would cover the map. */
export const TELEGRAM_MAX_SHOWN = 2

/** A longer text is given time to be read at a glance or two from the road. */
export function shownFor(notice: TelegramNotice): number {
  const letters = Array.from(notice.text ?? '').length
  return Math.min(TELEGRAM_LONGEST_MS, TELEGRAM_SHOWN_MS + Math.max(0, letters - 30) * 80)
}

/** A chat on the screen: its latest message, and how many came while it was shown. */
export interface TelegramEntry {
  notice: TelegramNotice
  /** Messages from this chat since it appeared (1 = just the one). */
  count: number
}

interface TelegramState {
  /** The chats on the screen, newest first. */
  entries: TelegramEntry[]
}

export const useTelegram = create<TelegramState>(() => ({ entries: [] }))

const timers = new Map<string, ReturnType<typeof setTimeout>>()

/** A chat's key: the same chat's messages share one entry. */
const chatKey = (notice: TelegramNotice) => `${notice.kind}:${notice.chat}`

/** A Telegram message came in: its chat goes on top (with how many it has sent), for a few seconds. */
export function showTelegram(notice: TelegramNotice): void {
  const key = chatKey(notice)
  if (notice.more) {
    // Its pictures came: into its banner, if that's still up and no newer message took it.
    const at = useTelegram
      .getState()
      .entries.findIndex((entry) => chatKey(entry.notice) === key && entry.notice.id === notice.id)
    if (at < 0) return
    useTelegram.setState((state) => ({
      entries: state.entries.map((entry, i) => (i === at ? { ...entry, notice } : entry)),
    }))
    // A sticker or GIF is seen as long as words are read, from when it shows.
    if (notice.attachment?.picture) leaveAfter(key, shownFor(notice))
    return
  }
  useTelegram.setState((state) => {
    const before = state.entries.find((entry) => chatKey(entry.notice) === key)
    const rest = state.entries.filter((entry) => chatKey(entry.notice) !== key)
    // The chat's photo stays while the next one's on its way.
    const latest = { ...notice, avatar: notice.avatar ?? before?.notice.avatar ?? null }
    const entries = [{ notice: latest, count: (before?.count ?? 0) + 1 }, ...rest].slice(0, TELEGRAM_MAX_SHOWN)
    for (const gone of [...timers.keys()]) {
      if (!entries.some((entry) => chatKey(entry.notice) === gone)) {
        clearTimeout(timers.get(gone))
        timers.delete(gone)
      }
    }
    return { entries }
  })
  leaveAfter(key, shownFor(notice))
}

function leaveAfter(key: string, ms: number): void {
  clearTimeout(timers.get(key))
  timers.set(
    key,
    setTimeout(() => {
      timers.delete(key)
      useTelegram.setState((state) => ({ entries: state.entries.filter((entry) => chatKey(entry.notice) !== key) }))
    }, ms),
  )
}

/** The banner's own words (English, Russian where the cabin's language is): kept here, not in the language files. */
const WORDS = {
  ru: {
    message: 'Новое сообщение',
    photo: 'Фото',
    sticker: 'Стикер',
    gif: 'GIF',
    video: 'Видео',
    videoNote: 'Видеосообщение',
    voice: 'Голосовое сообщение',
    audio: 'Музыка',
    file: 'Файл',
    location: 'Геопозиция',
    contact: 'Контакт',
    poll: 'Опрос',
    dice: 'Кубик',
    missedCall: 'Пропущенный звонок',
    other: 'Новое сообщение',
  },
  en: {
    message: 'New message',
    photo: 'Photo',
    sticker: 'Sticker',
    gif: 'GIF',
    video: 'Video',
    videoNote: 'Video message',
    voice: 'Voice message',
    audio: 'Music',
    file: 'File',
    location: 'Location',
    contact: 'Contact',
    poll: 'Poll',
    dice: 'Dice',
    missedCall: 'Missed call',
    other: 'New message',
  },
}

const SIGNS: Partial<Record<TelegramAttachment['kind'], string>> = {
  photo: '📷',
  video: '🎬',
  videoNote: '🎬',
  voice: '🎤',
  audio: '🎵',
  file: '📄',
  location: '📍',
  contact: '👤',
  poll: '📊',
  missedCall: '📞',
}

/** What a banner says: on top always a name; under it the words, or what was sent. */
export interface TelegramLines {
  /** Who wrote: in a group the person, in a channel its name. */
  name: string
  /** The group they wrote in. */
  chat: string | null
  body: string
  /** Only emoji, a few: shown large, as a sticker is. */
  large: boolean
}

/** What of a message its words are made from. */
export type TelegramSaid = Pick<TelegramNotice, 'chat' | 'sender' | 'text' | 'attachment' | 'hidden'>

export function telegramLines(notice: TelegramSaid, language: string): TelegramLines {
  const words = language.toLowerCase().startsWith('ru') ? WORDS.ru : WORDS.en
  const chatName = notice.chat.trim()
  const sender = notice.sender?.trim() || null
  const name = sender ?? (chatName || 'Telegram')
  const chat = sender && chatName ? chatName : null
  const lines = (body: string, large = false) => ({ name, chat, body, large })
  if (notice.hidden) return lines(words.message)
  if (notice.text) return lines(notice.text, onlyEmoji(notice.text))
  const sent = notice.attachment
  if (!sent) return lines(words.message)
  // The sticker or GIF itself says it all; until it's here (or where it can't be shown) its emoji does.
  if (sent.kind === 'sticker' || sent.kind === 'gif' || sent.kind === 'dice') {
    if (sent.picture) return lines('')
    return sent.emoji ? lines(sent.emoji, true) : lines(words[sent.kind])
  }
  const what = sent.name || words[sent.kind]
  const long = sent.seconds ? ` ${Math.floor(sent.seconds / 60)}:${String(sent.seconds % 60).padStart(2, '0')}` : ''
  const sign = SIGNS[sent.kind]
  return lines(`${sign ? `${sign} ` : ''}${what}${long}`)
}

/** Whether `text` is emoji alone, few enough to show large. */
export function onlyEmoji(text: string): boolean {
  const bare = text.replace(/\s/gu, '')
  if (
    !/^(?:\p{Extended_Pictographic}|\p{Emoji_Modifier}|\p{Regional_Indicator}|[\u200d\ufe0f\u20e3\u{e0020}-\u{e007f}])+$/u.test(
      bare,
    )
  )
    return false
  return [...new Intl.Segmenter().segment(bare)].length <= 5
}
