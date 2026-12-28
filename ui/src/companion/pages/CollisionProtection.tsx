import { useContext, useEffect, useState } from 'react'
import { call } from '../bridge'
import { Group, Note, Row, Switch } from '../room/parts'
import { RoomText } from '../room/room'

export function CollisionProtection({ disabled }: { disabled: boolean }) {
  const ru = useContext(RoomText).locale.startsWith('ru')
  const [enabled, setEnabled] = useState<boolean | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const title = ru ? 'Без урона при столкновениях' : 'Disable collision damage'
  useEffect(() => {
    let open = true
    call<boolean>('collision_protection', { enabled: null })
      .then((value) => {
        if (open) setEnabled(value)
      })
      .catch((reason) => {
        if (open) setError(String(reason))
      })
    return () => {
      open = false
    }
  }, [])

  async function change(next: boolean) {
    setBusy(true)
    setError('')
    try {
      setEnabled(await call<boolean>('collision_protection', { enabled: next }))
    } catch (reason) {
      setError(String(reason))
    } finally {
      setBusy(false)
    }
  }

  return (
    <>
      <Group title={ru ? 'Вождение · ETS2' : 'Driving · ETS2'} place={5}>
        <Row
          title={title}
          detail={
            busy
              ? ru
                ? 'Обновляем мод…'
                : 'Updating mod…'
              : ru
                ? 'Для всех машин игрока со следующего запуска. Износ от пробега и старые повреждения сохраняются.'
                : 'Applies to all player vehicles on next launch. Mileage wear and existing damage remain.'
          }
          accessory={
            <Switch
              label={title}
              on={enabled === true}
              disabled={disabled || busy || enabled === null}
              change={change}
            />
          }
        />
      </Group>
      {error && (
        <Note>
          {ru ? 'Не удалось изменить или прочитать настройку' : 'Could not load or update protection'} — {error}
        </Note>
      )}
    </>
  )
}
