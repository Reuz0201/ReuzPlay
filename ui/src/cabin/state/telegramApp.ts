import { create } from 'zustand'
import {
  isInHost,
  postToHost,
  type TelegramAppMessage,
  type TelegramChat,
  type TelegramMessage,
  type TelegramNotice,
  type TelegramPicture,
} from '../../shared/host'

/**
 * The Telegram app (apps/telegram/TelegramApp.tsx): the latest chats and an open chat's latest messages, as the host
 * reads them from the player's account (crates/telegram chats.rs). Asked for as the app is opened, as a message comes
 * in, and now and then while it's open; only kept here, never on disk. Nothing is marked as seen.
 */
interface TelegramAppState {
  /** `null`: not told yet. `off`: no account signed in. */
  status: 'off' | 'connecting' | 'ready' | null
  /** `null`: not here yet. */
  chats: TelegramChat[] | null
  /** The last list or messages asked for didn't come. */
  failed: boolean
  /** The chats' photos, by chat. */
  avatars: Readonly<Record<string, string>>
  /** The chat open, by its id; `null`: the list. */
  open: string | null
  /** The open chat's messages, oldest first; `null`: not here yet. */
  messages: TelegramMessage[] | null
  /** The open chat's pictures, by message. */
  pictures: Readonly<Record<number, TelegramPicture>>
}

const EMPTY: TelegramAppState = {
  status: null,
  chats: null,
  failed: false,
  avatars: {},
  open: null,
  messages: null,
  pictures: {},
}

export const useTelegramApp = create<TelegramAppState>(() => EMPTY)

/** How often the app asks anew while it's open (what the player sent or read on the phone comes with no notice). */
const REFRESH_MS = 60_000
/** Messages that come together are asked for once. */
const SETTLE_MS = 400

let shown = false
let refreshing: ReturnType<typeof setInterval> | undefined
let settling: ReturnType<typeof setTimeout> | undefined

function askChats(): void {
  postToHost({ type: 'telegramChats', have: Object.keys(useTelegramApp.getState().avatars) })
}

function askMessages(): void {
  const { open, pictures } = useTelegramApp.getState()
  if (open !== null) postToHost({ type: 'telegramMessages', chat: open, have: Object.keys(pictures).map(Number) })
}

export function refreshTelegram(): void {
  useTelegramApp.setState({ failed: false })
  askChats()
  askMessages()
}

/** The app is on the screen until the function returned is called. */
export function watchTelegram(): () => void {
  shown = true
  // The onboarding's demo and a browser have no account to read.
  if (!isInHost()) useTelegramApp.setState((state) => ({ status: state.status ?? 'off' }))
  refreshTelegram()
  refreshing = setInterval(refreshTelegram, REFRESH_MS)
  return () => {
    shown = false
    clearInterval(refreshing)
    clearTimeout(settling)
  }
}

export function openTelegramChat(chat: string): void {
  useTelegramApp.setState({ open: chat, messages: null, pictures: {}, failed: false })
  askMessages()
}

export function closeTelegramChat(): void {
  useTelegramApp.setState({ open: null, messages: null, pictures: {}, failed: false })
}

/** A message came in: what the app shows is asked for anew. Whether its chat is the one on the screen, which shows it
 * without a banner. */
export function noticeInTelegramApp(notice: TelegramNotice): boolean {
  if (!shown) return false
  if (!notice.more) {
    clearTimeout(settling)
    settling = setTimeout(refreshTelegram, SETTLE_MS)
  }
  return notice.chatId !== '' && notice.chatId === useTelegramApp.getState().open
}

export function receiveTelegramApp(message: TelegramAppMessage): void {
  const state = useTelegramApp.getState()
  switch (message.type) {
    case 'telegramStatus': {
      if (message.status === state.status) return
      // Signed out: nothing of the account stays on the screen.
      if (message.status === 'off') {
        useTelegramApp.setState({ ...EMPTY, status: 'off' })
        return
      }
      useTelegramApp.setState({ status: message.status })
      // Back, or signed in, with the app open: what was asked for meanwhile wasn't read.
      if (message.status === 'ready' && state.status !== null && shown) refreshTelegram()
      return
    }
    case 'telegramChats':
      useTelegramApp.setState(message.chats ? { chats: message.chats, failed: false } : { failed: true })
      return
    case 'telegramAvatar':
      useTelegramApp.setState({ avatars: { ...state.avatars, [message.chat]: message.src } })
      return
    case 'telegramMessages':
      // One closed meanwhile.
      if (message.chat !== state.open) return
      useTelegramApp.setState(message.messages ? { messages: message.messages, failed: false } : { failed: true })
      return
    case 'telegramPicture':
      if (message.chat !== state.open) return
      useTelegramApp.setState({ pictures: { ...state.pictures, [message.id]: message.picture } })
  }
}

const WORDS = {
  ru: {
    signIn: 'Войдите в Telegram',
    signInNote: 'В окне ReuzPlay на компьютере: Аккаунты › Telegram.',
    connecting: 'Подключение к Telegram…',
    loading: 'Загрузка…',
    failed: 'Не удалось загрузить',
    retry: 'Повторить',
    noChats: 'Чатов пока нет',
    noMessages: 'Сообщений пока нет',
    hidden: 'Текст сообщений скрыт в настройках Telegram в ReuzPlay.',
    saved: 'Избранное',
    you: 'Вы',
    back: 'Назад',
    sound: 'Звук уведомлений Telegram',
    soundNote: 'Играет из динамиков грузовика, когда приходит сообщение.',
    volume: 'Громкость уведомлений',
  },
  en: {
    signIn: 'Sign in to Telegram',
    signInNote: 'In ReuzPlay’s window on the PC: Accounts › Telegram.',
    connecting: 'Connecting to Telegram…',
    loading: 'Loading…',
    failed: 'Couldn’t load',
    retry: 'Try Again',
    noChats: 'No chats yet',
    noMessages: 'No messages yet',
    hidden: 'What messages say is hidden in ReuzPlay’s Telegram settings.',
    saved: 'Saved Messages',
    you: 'You',
    back: 'Back',
    sound: 'Telegram Notification Sound',
    soundNote: 'Plays from the truck’s speakers when a message comes in.',
    volume: 'Notification Volume',
  },
}

/** The app's words: English, Russian where the cabin's language is (as the banner's: state/telegram.ts). */
export function telegramWords(language: string): (typeof WORDS)['en'] {
  return language.toLowerCase().startsWith('ru') ? WORDS.ru : WORDS.en
}

/** When a message was sent (the real time, not the game's): today the time, else the day. */
export function sentAt(at: number, locale: string, hours24: boolean, now = new Date()): string {
  const date = new Date(at * 1000)
  if (date.toDateString() === now.toDateString()) {
    return new Intl.DateTimeFormat(locale, {
      hour: hours24 ? '2-digit' : 'numeric',
      minute: '2-digit',
      hour12: !hours24,
    }).format(date)
  }
  const year = date.getFullYear() === now.getFullYear() ? undefined : ('numeric' as const)
  return new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short', year }).format(date)
}
