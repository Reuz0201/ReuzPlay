import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { PageMessage, TelegramChat, TelegramNotice } from '../../shared/host'
import { chime, hearCab, tryChime } from './chime'
import {
  closeTelegramChat,
  noticeInTelegramApp,
  openTelegramChat,
  receiveTelegramApp,
  sentAt,
  useTelegramApp,
  watchTelegram,
} from './telegramApp'

const chat = (id: string): TelegramChat => ({ id, kind: 'private', name: id, saved: false, unread: 0, last: null })
const notice = (chatId: string, more = false) => ({ id: 1, chatId, more }) as TelegramNotice
let posted: PageMessage[] = []
let stop = () => {}

describe('the Telegram app', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    posted = []
    vi.stubGlobal('window', { chrome: { webview: { postMessage: (m: PageMessage) => posted.push(m) } } })
    receiveTelegramApp({ type: 'telegramStatus', status: 'off' })
    useTelegramApp.setState({ status: null })
    stop = watchTelegram()
  })
  afterEach(() => {
    stop()
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('asks for the chats as it opens, and again once Telegram is back', () => {
    expect(posted).toEqual([{ type: 'telegramChats', have: [] }])
    receiveTelegramApp({ type: 'telegramStatus', status: 'connecting' })
    receiveTelegramApp({ type: 'telegramStatus', status: 'ready' })
    expect(posted).toHaveLength(2)
    // Said again with each answer: nothing more to ask.
    receiveTelegramApp({ type: 'telegramStatus', status: 'ready' })
    expect(posted).toHaveLength(2)
  })

  it('takes only the open chat’s messages and pictures', () => {
    openTelegramChat('7')
    expect(posted.at(-1)).toEqual({ type: 'telegramMessages', chat: '7', have: [] })
    receiveTelegramApp({ type: 'telegramMessages', chat: '8', messages: [] })
    expect(useTelegramApp.getState().messages).toBeNull()
    receiveTelegramApp({ type: 'telegramMessages', chat: '7', messages: [] })
    receiveTelegramApp({ type: 'telegramPicture', chat: '7', id: 3, picture: { format: 'image', src: 'data:,' } })
    expect(useTelegramApp.getState().messages).toEqual([])
    closeTelegramChat()
    expect(useTelegramApp.getState().pictures).toEqual({})
  })

  it('shows the open chat’s message itself, without a banner, and asks anew once for several', () => {
    openTelegramChat('7')
    posted = []
    expect(noticeInTelegramApp(notice('7'))).toBe(true)
    expect(noticeInTelegramApp(notice('8'))).toBe(false)
    vi.advanceTimersByTime(500)
    expect(posted.map((m) => m.type)).toEqual(['telegramChats', 'telegramMessages'])
    stop()
    expect(noticeInTelegramApp(notice('7'))).toBe(false)
  })

  it('keeps nothing of an account signed out', () => {
    receiveTelegramApp({ type: 'telegramChats', chats: [chat('7')] })
    receiveTelegramApp({ type: 'telegramAvatar', chat: '7', src: 'data:,' })
    receiveTelegramApp({ type: 'telegramStatus', status: 'off' })
    expect(useTelegramApp.getState()).toMatchObject({ status: 'off', chats: null, avatars: {} })
  })

  it('keeps the list shown when asking anew fails', () => {
    receiveTelegramApp({ type: 'telegramChats', chats: [chat('7')] })
    receiveTelegramApp({ type: 'telegramChats', chats: null })
    expect(useTelegramApp.getState().chats).toHaveLength(1)
  })
})

it('says the time today, the day before that', () => {
  const now = new Date(2026, 11, 22, 15, 0)
  expect(sentAt(new Date(2026, 11, 22, 9, 5).getTime() / 1000, 'ru-RU', true, now)).toBe('09:05')
  expect(sentAt(new Date(2026, 11, 3, 9, 5).getTime() / 1000, 'ru-RU', true, now)).toMatch(/^3 дек/)
})

it('chimes once for the cab it was told of, through its speakers, and never without one', () => {
  const calls: string[] = []
  const way = Object.fromEntries(
    ['speakers', 'head', 'outside', 'tick', 'rest'].map((name) => [name, () => calls.push(name)]),
  )
  vi.stubGlobal('window', { westplayCabSound: () => way })
  vi.stubGlobal(
    'Audio',
    class {
      paused = true
      addEventListener() {}
      pause() {}
      play = () => Promise.resolve(void calls.push('play'))
    },
  )
  chime(0.8)
  expect(calls).toEqual([])
  hearCab({ type: 'cabSound', speakers: [], head: { x: 0 }, outside: false, distance: 0 })
  chime(0.8)
  chime(0.8)
  expect(calls).toEqual(['head', 'outside', 'speakers', 'tick', 'play'])
  // Tried in Settings: once the host has said the cab, and only once.
  calls.length = 0
  tryChime(0.5)
  expect(calls).toEqual([])
  const told = { type: 'cabSound', speakers: [], head: null, outside: false, distance: 0 } as const
  hearCab({ ...told, speakers: [] })
  hearCab({ ...told, speakers: [] })
  expect(calls.filter((call) => call === 'play')).toHaveLength(1)
  // Turned right down: nothing at all.
  chime(0)
  expect(calls.filter((call) => call === 'play')).toHaveLength(1)
  vi.unstubAllGlobals()
})
