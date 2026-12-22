import { useEffect, useRef, useState } from 'react'
import { Button, Checking, Group, Note, Row, Switch } from '../room/parts'
import {
  telegramExample,
  telegramRequestCode,
  telegramSetup,
  telegramSettings,
  telegramSignOut,
  telegramStatus,
  telegramSubmitCode,
  telegramSubmitPassword,
  telegramWords,
  type TelegramSettings,
  type TelegramSnapshot,
} from '../telegram'
import './telegram.css'

/** How often the sign-in's state is asked for. */
const POLL_MS = 1000

/** The sign-in to Telegram and what the screen is told of (the Accounts page). */
export function TelegramPanel() {
  const w = telegramWords(typeof navigator === 'undefined' ? 'en' : navigator.language)
  const [snapshot, setSnapshot] = useState<TelegramSnapshot | null>(null)

  useEffect(() => {
    let alive = true
    const ask = () =>
      telegramStatus().then(
        (next) => alive && setSnapshot(next),
        () => {},
      )
    void ask()
    const timer = setInterval(ask, POLL_MS)
    return () => {
      alive = false
      clearInterval(timer)
    }
  }, [])

  // A step done: asked for again at once, not at the next tick.
  const refresh = () => void telegramStatus().then(setSnapshot, () => {})
  const state = snapshot?.state ?? null

  return (
    <>
      <Group title={w.title} place={5}>
        {!snapshot ? (
          <Row title={w.connecting} accessory={<Checking />} />
        ) : !snapshot.configured ? (
          <Credentials w={w} done={refresh} />
        ) : state === null || state.state === 'connecting' ? (
          <Row title={w.connecting} accessory={<Checking />} />
        ) : state.state === 'signedOut' ? (
          <Field
            label={w.phone}
            button={w.sendCode}
            type="text"
            send={(phone) => telegramRequestCode(phone).then(refresh)}
          />
        ) : state.state === 'codeSent' ? (
          <Field label={w.code} button={w.signIn} type="text" send={(code) => telegramSubmitCode(code).then(refresh)} />
        ) : state.state === 'passwordNeeded' ? (
          <Field
            label={w.password}
            detail={state.hint ? `${w.passwordHint}: ${state.hint}` : undefined}
            button={w.confirm}
            type="password"
            send={(password) => telegramSubmitPassword(password).then(refresh)}
          />
        ) : (
          <Row
            title={state.name}
            detail={w.signedInAs}
            accessory={
              <Button glass small onClick={() => void telegramSignOut().then(refresh)}>
                {w.signOut}
              </Button>
            }
          />
        )}
        {state?.state === 'signedIn' && snapshot?.route && (
          <Row title={w.connection} detail={w.routes[snapshot.route]} />
        )}
        <Example w={w} />
      </Group>
      {snapshot?.problem && <Note tone="bad">{w.problems[snapshot.problem]}</Note>}
      {snapshot?.configured && state?.state === 'signedIn' && (
        <Choices w={w} settings={snapshot.settings} done={refresh} />
      )}
      {snapshot && !snapshot.configured && <Note tone="calm">{w.notConfigured}</Note>}
      <Note tone="calm">{w.note}</Note>
    </>
  )
}

/** A made-up message on the truck's screen: words one time, emoji the next. */
function Example({ w }: { w: ReturnType<typeof telegramWords> }) {
  const shown = useRef(0)
  const show = () => {
    const text = w.exampleTexts[shown.current++ % w.exampleTexts.length]
    void telegramExample(w.exampleName, text).catch(() => {})
  }
  return (
    <Row
      title={w.example}
      detail={w.exampleDetail}
      accessory={
        <Button glass small onClick={show}>
          {w.show}
        </Button>
      }
    />
  )
}

/** One box and its button: a phone number, a code, a password. */
function Field({
  label,
  detail,
  button,
  type,
  send,
}: {
  label: string
  detail?: string
  button: string
  type: 'text' | 'password'
  send(value: string): Promise<unknown>
}) {
  const [value, setValue] = useState('')
  const [busy, setBusy] = useState(false)
  const go = () => {
    if (!value.trim() || busy) return
    setBusy(true)
    send(value).finally(() => {
      setBusy(false)
      setValue('')
    })
  }
  return (
    <Row
      title={label}
      detail={detail}
      accessory={
        <span className="tg-field">
          <input
            className="tg-input"
            type={type}
            value={value}
            autoComplete="off"
            spellCheck={false}
            aria-label={label}
            onChange={(event) => setValue(event.target.value)}
            onKeyDown={(event) => event.key === 'Enter' && go()}
          />
          <Button glass small busy={busy} disabled={!value.trim()} onClick={go}>
            {button}
          </Button>
        </span>
      }
    />
  )
}

/** The player's api id and hash. */
function Credentials({ w, done }: { w: ReturnType<typeof telegramWords>; done(): void }) {
  const [id, setId] = useState('')
  const [hash, setHash] = useState('')
  const [busy, setBusy] = useState(false)
  const valid = /^\d+$/.test(id.trim()) && hash.trim().length >= 16
  const save = () => {
    if (!valid || busy) return
    setBusy(true)
    telegramSetup(Number(id.trim()), hash.trim())
      .then(done, () => {})
      .finally(() => setBusy(false))
  }
  return (
    <Row
      title={`${w.apiId} / ${w.apiHash}`}
      accessory={
        <span className="tg-field">
          <input
            className="tg-input tg-short"
            value={id}
            placeholder={w.apiId}
            aria-label={w.apiId}
            inputMode="numeric"
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => setId(event.target.value)}
          />
          <input
            className="tg-input"
            value={hash}
            placeholder={w.apiHash}
            aria-label={w.apiHash}
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => setHash(event.target.value)}
          />
          <Button glass small busy={busy} disabled={!valid} onClick={save}>
            {w.save}
          </Button>
        </span>
      }
    />
  )
}

/** What the screen is told of. */
function Choices({
  w,
  settings,
  done,
}: {
  w: ReturnType<typeof telegramWords>
  settings: TelegramSettings
  done(): void
}) {
  const change = (patch: Partial<TelegramSettings>) => void telegramSettings({ ...settings, ...patch }).then(done)
  const toggle = (label: string, on: boolean, patch: (on: boolean) => Partial<TelegramSettings>) => (
    <Row title={label} accessory={<Switch on={on} label={label} change={(next) => change(patch(next))} />} />
  )
  return (
    <Group place={6}>
      {toggle(w.showText, settings.privacy === 'nameAndText', (on) => ({ privacy: on ? 'nameAndText' : 'nameOnly' }))}
      {toggle(w.privateChats, settings.privateChats, (privateChats) => ({ privateChats }))}
      {toggle(w.groups, settings.groups, (groups) => ({ groups }))}
      {toggle(w.channels, settings.channels, (channels) => ({ channels }))}
      {toggle(w.bots, settings.bots, (bots) => ({ bots }))}
    </Group>
  )
}
