import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { TelegramNotice } from '../../shared/host'
import { showTelegram, TELEGRAM_MAX_SHOWN, TELEGRAM_SHOWN_MS, telegramLines, useTelegram } from './telegram'

const notice = (over: Partial<TelegramNotice> = {}): TelegramNotice => ({
  id: 1,
  kind: 'private',
  chat: 'Anna',
  sender: null,
  text: 'hi',
  media: false,
  at: 0,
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
    expect(chats()).toEqual(['D', 'C', 'B'])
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

  it('words, who wrote in a group, and pictures', () => {
    expect(telegramLines(notice())).toEqual({ title: 'Anna', body: 'hi' })
    expect(telegramLines(notice({ kind: 'group', chat: 'Team', sender: 'Max' }))).toEqual({ title: 'Team · Max', body: 'hi' })
    expect(telegramLines(notice({ text: null }))).toEqual({ title: 'Anna', body: '' })
    expect(telegramLines(notice({ text: null, media: true }))).toEqual({ title: 'Anna', body: '📎' })
  })
})
