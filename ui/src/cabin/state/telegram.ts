import { create } from 'zustand'
import type { TelegramNotice } from '../../shared/host'

/** How long a message stays on the screen. */
export const TELEGRAM_SHOWN_MS = 8000
/** How many chats are shown at once: the newest, each once. */
export const TELEGRAM_MAX_SHOWN = 3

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
  useTelegram.setState((state) => {
    const before = state.entries.find((entry) => chatKey(entry.notice) === key)
    const rest = state.entries.filter((entry) => chatKey(entry.notice) !== key)
    const entries = [{ notice, count: (before?.count ?? 0) + 1 }, ...rest].slice(0, TELEGRAM_MAX_SHOWN)
    for (const gone of [...timers.keys()]) {
      if (!entries.some((entry) => chatKey(entry.notice) === gone)) {
        clearTimeout(timers.get(gone))
        timers.delete(gone)
      }
    }
    return { entries }
  })
  clearTimeout(timers.get(key))
  timers.set(
    key,
    setTimeout(() => {
      timers.delete(key)
      useTelegram.setState((state) => ({ entries: state.entries.filter((entry) => chatKey(entry.notice) !== key) }))
    }, TELEGRAM_SHOWN_MS),
  )
}

/** What a banner says: who (the chat, and in a group who wrote), and under it the words or what was sent. */
export function telegramLines(notice: TelegramNotice): { title: string; body: string } {
  const title = notice.sender ? `${notice.chat} · ${notice.sender}` : notice.chat
  if (notice.text !== null) return { title, body: notice.text }
  return { title, body: notice.media ? '📎' : '' }
}
