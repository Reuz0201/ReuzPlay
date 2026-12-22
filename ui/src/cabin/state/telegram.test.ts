import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { TelegramAttachment, TelegramNotice } from '../../shared/host'
import {
  onlyEmoji,
  shownFor,
  showTelegram,
  TELEGRAM_LONGEST_MS,
  TELEGRAM_MAX_SHOWN,
  TELEGRAM_SHOWN_MS,
  telegramLines,
  useTelegram,
} from './telegram'

const notice = (over: Partial<TelegramNotice> = {}): TelegramNotice => ({
  id: 1,
  chatId: '7',
  kind: 'private',
  chat: 'Anna',
  sender: null,
  text: 'hi',
  attachment: null,
  hidden: false,
  avatar: null,
  more: false,
  at: 0,
  ...over,
})
const sent = (kind: TelegramAttachment['kind'], over: Partial<TelegramAttachment> = {}): TelegramAttachment => ({
  kind,
  emoji: null,
  name: null,
  seconds: null,
  picture: null,
  ...over,
})
const chats = () => useTelegram.getState().entries.map((entry) => entry.notice.chat)

describe('Telegram notices', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    useTelegram.setState({ entries: [] })
  })
  afterEach(() => {
    vi.advanceTimersByTime(TELEGRAM_SHOWN_MS * 2)
    vi.useRealTimers()
  })

  it('shows a message, then lets it go', () => {
    showTelegram(notice())
    expect(chats()).toEqual(['Anna'])
    vi.advanceTimersByTime(TELEGRAM_SHOWN_MS + 1)
    expect(chats()).toEqual([])
  })

  it('shows who else writes: each chat once, newest first, a few at a time', () => {
    showTelegram(notice({ chat: 'A' }))
    showTelegram(notice({ chat: 'B' }))
    showTelegram(notice({ chat: 'C' }))
    showTelegram(notice({ chat: 'D' }))
    expect(chats()).toEqual(['D', 'C'])
    expect(chats().length).toBe(TELEGRAM_MAX_SHOWN)
  })

  it('a chat writing again moves to the top with its count, and its wait restarts', () => {
    showTelegram(notice({ chat: 'A', text: 'one' }))
    showTelegram(notice({ chat: 'B' }))
    vi.advanceTimersByTime(TELEGRAM_SHOWN_MS - 100)
    showTelegram(notice({ chat: 'A', text: 'two' }))
    expect(chats()).toEqual(['A', 'B'])
    expect(useTelegram.getState().entries[0]).toMatchObject({ count: 2 })
    expect(useTelegram.getState().entries[0].notice.text).toBe('two')
    vi.advanceTimersByTime(500)
    expect(chats()).toEqual(['A'])
  })

  it('its pictures come into its banner, counted once and never brought back', () => {
    showTelegram(notice({ id: 7, text: null, attachment: sent('sticker', { emoji: '😂' }) }))
    const picture = { format: 'image' as const, src: 'data:image/webp;base64,AA' }
    const full = notice({
      id: 7,
      text: null,
      attachment: sent('sticker', { emoji: '😂', picture }),
      avatar: 'data:a',
      more: true,
    })
    vi.advanceTimersByTime(TELEGRAM_SHOWN_MS - 100)
    showTelegram(full)
    expect(useTelegram.getState().entries).toMatchObject([
      { count: 1, notice: { attachment: { picture }, avatar: 'data:a' } },
    ])
    // Seen as long as words are.
    vi.advanceTimersByTime(TELEGRAM_SHOWN_MS - 100)
    expect(chats()).toEqual(['Anna'])
    // The chat's photo stays for its next message; an older message's pictures don't replace that.
    showTelegram(notice({ id: 8, text: 'next' }))
    showTelegram(full)
    expect(useTelegram.getState().entries).toMatchObject([
      { count: 2, notice: { id: 8, text: 'next', avatar: 'data:a' } },
    ])
    vi.advanceTimersByTime(TELEGRAM_LONGEST_MS)
    showTelegram(full)
    expect(chats()).toEqual([])
  })

  it('a long text stays longer, up to a point', () => {
    expect(shownFor(notice())).toBe(TELEGRAM_SHOWN_MS)
    expect(shownFor(notice({ text: 'a'.repeat(80) }))).toBeGreaterThan(TELEGRAM_SHOWN_MS)
    expect(shownFor(notice({ text: 'a'.repeat(5000) }))).toBe(TELEGRAM_LONGEST_MS)
  })

  it('always a name on top: the person’s in a group, with the group beside it', () => {
    expect(telegramLines(notice(), 'en-us')).toEqual({ name: 'Anna', chat: null, body: 'hi', large: false })
    const group = notice({ kind: 'group', chat: 'Team', sender: 'Max' })
    expect(telegramLines(group, 'en-us')).toMatchObject({ name: 'Max', chat: 'Team', body: 'hi' })
    expect(telegramLines(notice({ kind: 'group', chat: 'Team' }), 'en-us')).toMatchObject({ name: 'Team', chat: null })
    expect(telegramLines(notice({ chat: ' ' }), 'en-us').name).toBe('Telegram')
  })

  it('under it always something: the words, or what was sent', () => {
    const body = (over: Partial<TelegramNotice>) => telegramLines(notice({ text: null, ...over }), 'ru-RU')
    expect(body({ hidden: true }).body).toBe('Новое сообщение')
    expect(body({}).body).toBe('Новое сообщение')
    expect(body({ attachment: sent('voice', { seconds: 67 }) }).body).toBe('🎤 Голосовое сообщение 1:07')
    expect(body({ attachment: sent('file', { name: 'cmr.pdf' }) }).body).toBe('📄 cmr.pdf')
    expect(body({ attachment: sent('gif') }).body).toBe('GIF')
    expect(body({ attachment: sent('sticker', { emoji: '😂' }) })).toMatchObject({ body: '😂', large: true })
    // The sticker itself, once it's here, needs no words.
    const picture = { format: 'video' as const, src: 'data:' }
    expect(body({ attachment: sent('sticker', { emoji: '😂', picture }) }).body).toBe('')
  })

  it('a few emoji alone are shown large', () => {
    for (const text of ['😂', '👍🏽', '❤️', '👨‍👩‍👧 🇷🇺', '😂😂😂']) expect(onlyEmoji(text), text).toBe(true)
    for (const text of ['ок 😂', '5', '#1', '', '😂😂😂😂😂😂']) expect(onlyEmoji(text), text).toBe(false)
  })
})
