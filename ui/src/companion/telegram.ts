import { call } from './bridge'

/** What the companion shows of the Telegram notifications (crates/telegram `Snapshot`). */
export type TelegramState =
  | { state: 'connecting' }
  | { state: 'signedOut' }
  | { state: 'codeSent' }
  | { state: 'passwordNeeded'; hint: string | null }
  | { state: 'signedIn'; name: string }

export type TelegramProblem = 'wrongCode' | 'wrongPassword' | 'phone' | 'signUp' | 'network'

/** How Telegram is reached (crates/telegram `Route`). */
export type TelegramRoute = 'systemProxy' | 'web' | 'webUnnamed' | 'direct'

export interface TelegramSettings {
  privacy: 'nameAndText' | 'nameOnly'
  privateChats: boolean
  groups: boolean
  channels: boolean
  bots: boolean
  maxText: number
}

export interface TelegramSnapshot {
  configured: boolean
  state: TelegramState | null
  problem: TelegramProblem | null
  route: TelegramRoute | null
  settings: TelegramSettings
}

export const telegramStatus = () => call<TelegramSnapshot>('telegram_status')
export const telegramSetup = (apiId: number, apiHash: string) => call<void>('telegram_setup', { apiId, apiHash })
export const telegramRequestCode = (phone: string) => call<void>('telegram_request_code', { phone })
export const telegramSubmitCode = (code: string) => call<void>('telegram_submit_code', { code })
export const telegramSubmitPassword = (password: string) => call<void>('telegram_submit_password', { password })
export const telegramSignOut = () => call<void>('telegram_sign_out')
export const telegramExample = (name: string, text: string) => call<void>('telegram_example', { name, text })
export const telegramSettings = (settings: TelegramSettings) => call<void>('telegram_settings', { settings })

/** The page's words (English, Russian where the system's is): kept here, not in the companion's language files. */
export function telegramWords(language: string) {
  const ru = language.toLowerCase().startsWith('ru')
  return ru
    ? {
        title: 'Telegram',
        notConfigured:
          'Нужны свои api_id и api_hash с my.telegram.org (раздел API development tools). Они остаются только на этом ПК.',
        apiId: 'api_id',
        apiHash: 'api_hash',
        save: 'Сохранить',
        connecting: 'Подключение…',
        phone: 'Телефон (+7…)',
        sendCode: 'Выслать код',
        code: 'Код из Telegram',
        signIn: 'Войти',
        password: 'Облачный пароль',
        confirm: 'Подтвердить',
        passwordHint: 'Подсказка',
        signedInAs: 'Вход выполнен',
        signOut: 'Выйти',
        showText: 'Показывать текст сообщений',
        privateChats: 'Личные чаты',
        groups: 'Группы',
        channels: 'Каналы',
        bots: 'Боты',
        note: 'ReuzPlay только показывает новые входящие сообщения и ничего не отправляет.',
        connection: 'Связь',
        routes: {
          systemProxy: 'Через VPN-приложение (системный прокси)',
          web: 'Через веб-вход Telegram, VPN не нужен',
          webUnnamed: 'Через веб-вход Telegram, VPN не нужен',
          direct: 'Напрямую',
        } satisfies Record<TelegramRoute, string>,
        example: 'Пример сообщения',
        exampleDetail: 'Покажет его на экране грузовика',
        show: 'Показать',
        exampleName: 'Соня',
        exampleTexts: ['Привет! Ты уже подъезжаешь? Мы ждём тебя у склада, выгрузка до шести.', '😂😂'],
        problems: {
          wrongCode: 'Неверный код.',
          wrongPassword: 'Неверный пароль.',
          phone: 'Telegram не принял номер (или просит подождать).',
          signUp: 'Этот номер не зарегистрирован в Telegram: зарегистрируйтесь в приложении Telegram.',
          network: 'Нет связи с Telegram. ReuzPlay пробует снова сам.',
        } satisfies Record<TelegramProblem, string>,
      }
    : {
        title: 'Telegram',
        notConfigured:
          'You need your own api_id and api_hash from my.telegram.org (API development tools). They stay on this PC.',
        apiId: 'api_id',
        apiHash: 'api_hash',
        save: 'Save',
        connecting: 'Connecting…',
        phone: 'Phone (+1…)',
        sendCode: 'Send code',
        code: 'Code from Telegram',
        signIn: 'Sign in',
        password: 'Cloud password',
        confirm: 'Confirm',
        passwordHint: 'Hint',
        signedInAs: 'Signed in',
        signOut: 'Sign out',
        showText: 'Show the messages’ text',
        privateChats: 'Private chats',
        groups: 'Groups',
        channels: 'Channels',
        bots: 'Bots',
        note: 'ReuzPlay only shows new incoming messages as they arrive and never sends anything.',
        connection: 'Connection',
        routes: {
          systemProxy: 'Through your VPN app (the system proxy)',
          web: 'Through Telegram’s web entrance, no VPN needed',
          webUnnamed: 'Through Telegram’s web entrance, no VPN needed',
          direct: 'Direct',
        } satisfies Record<TelegramRoute, string>,
        example: 'Example message',
        exampleDetail: 'Shows it on the truck’s screen',
        show: 'Show',
        exampleName: 'Sonia',
        exampleTexts: ['Hi! Are you nearly there? We’re waiting at the warehouse, unloading ends at six.', '😂😂'],
        problems: {
          wrongCode: 'That code is wrong.',
          wrongPassword: 'That password is wrong.',
          phone: 'Telegram didn’t accept that number (or asks you to wait).',
          signUp: 'That number has no Telegram account: sign up in the Telegram app first.',
          network: 'Can’t reach Telegram. ReuzPlay keeps trying.',
        } satisfies Record<TelegramProblem, string>,
      }
}
