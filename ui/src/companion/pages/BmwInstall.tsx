import { useContext, useState, useEffect } from 'react'
import { call } from '../bridge'
import { Group, Row, Note, Button } from '../room/parts'
import { RoomText } from '../room/room'
import type { ProfileCheck } from '../setup'

export function BmwInstall({ profiles, disabled }: { profiles: ProfileCheck[]; disabled: boolean }) {
  const ru = useContext(RoomText).locale.startsWith('ru')
  const [job, start] = useState<string | null>(null)
  const [info, set] = useState('')
  useEffect(() => {
    if (!job || disabled) return
    let live = true,
      timer = 0,
      tries = 0
    async function run() {
      try {
        await call<void>('install_bmw', { profile: job, poll: tries > 0 })
        if (!live) return
        set(
          ru
            ? 'Готово. Для потолочного экрана переустанови ReuzPlay и выбери Cinema 24 в сервисе.'
            : 'Done. Reinstall ReuzPlay and select Cinema 24 at the garage for the roof screen.',
        )
      } catch (e) {
        if (!live) return
        if (String(e) === 'downloadBMW' && ++tries < 75) {
          set(
            ru
              ? 'Скачай BMW v1.1 в Загрузки. Ждём файл до 5 минут.'
              : 'Download BMW v1.1 to Downloads. Waiting up to 5 minutes.',
          )
          timer = window.setTimeout(run, 4000)
          return
        }
        set(String(e))
      }
      start(null)
    }
    void run()
    return () => {
      live = false
      window.clearTimeout(timer)
    }
  }, [job, disabled, ru])
  useEffect(() => {
    if (disabled) start(null)
  }, [disabled])
  if (!profiles.length) return null
  return (
    <>
      <Group place={6} title="BMW M3 CS v1.1 · ETS2">
        {profiles.map((p) => (
          <Row
            key={p.dir}
            title={p.name}
            detail={ru ? 'Приоритет 1 — фикс и бак 200 л, 2 — BMW' : 'Priority 1 — fuel fix and 200 L tank, 2 — BMW'}
            accessory={
              <Button
                disabled={disabled || !!job}
                onClick={() => {
                  set('')
                  start(p.dir)
                }}
              >
                {ru ? 'Установить' : 'Install'}
              </Button>
            }
          />
        ))}
      </Group>
      {info && <Note>{info}</Note>}
    </>
  )
}
