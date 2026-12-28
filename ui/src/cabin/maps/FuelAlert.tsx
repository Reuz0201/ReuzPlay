import { useEffect, useMemo, useState } from 'react'
import { formatTripDistance } from '../../shared/format'
import { useLive, type LiveState } from '../state/store'
import { useText } from '../state/text'
import { answerText } from './Destinations'
import { candidates, fuelStations, needsFuel, pickStation } from './fuelPlan'
import { useMapScale } from './mapData'
import { usePlaces } from './places'
import { askDetours, changeRoute } from './routeChange'
import './fuelAlert.css'

export function FuelAlert() {
  const route = useLive((s) => s.route)
  const needed = useLive(({ telemetry: t }) => !!t && needsFuel(t.navigationDistance, t.fuelRange))
  if (!needed || !route) return null
  const end = route.nodes.at(-1)?.position
  return <Suggestion key={end?.join(',')} route={route} />
}

function Suggestion({ route }: { route: NonNullable<LiveState['route']> }) {
  const text = useText()
  const ru = text.locale.startsWith('ru')
  const places = usePlaces()
  const scale = useMapScale()
  const mph = useLive((s) => s.mph)
  const stops = useLive((s) => s.routeStops)
  const left = useLive((s) => Math.round((s.telemetry?.navigationDistance ?? 0) / 100) * 100)
  const range = useLive((s) => Math.floor((s.telemetry?.fuelRange ?? 0) * 10) / 10)
  const stations = useMemo(() => (places ? fuelStations(route, places, scale) : []), [route, places, scale])
  const options = candidates(
    stations,
    left,
    range,
    stops.map((i) => route.distances[i]),
  )
  const ids = options?.map((s) => s.place.node).join(',') ?? ''
  const [detour, setDetour] = useState<{ ids: string; seconds: (number | null)[] } | null>(null)
  const [collapsed, setCollapsed] = useState(false)
  const [busy, setBusy] = useState(false)
  const [added, setAdded] = useState(false)
  const [error, setError] = useState('')
  useEffect(() => {
    if (!ids) return
    let current = true
    const timer = setTimeout(
      () =>
        void askDetours(ids.split(',')).then((seconds) => {
          if (current) setDetour({ ids, seconds })
        }),
      250,
    )
    return () => {
      current = false
      clearTimeout(timer)
    }
  }, [ids])
  const station = pickStation(options ?? [], detour?.ids === ids ? detour.seconds : [], scale, range)
  const node = station?.place.node
  useEffect(() => setError(''), [node])
  const distance = (m: number) => {
    const label = formatTripDistance(m, text.decimal, mph)
    return ru ? label.replace(/ km$/, ' км').replace(/ m$/, ' м') : label
  }
  async function add() {
    if (!node || busy || useLive.getState().route !== route) return
    setBusy(true)
    const result = await changeRoute('addStop', node)
    setBusy(false)
    if (result === 'done') setAdded(true)
    else setError(answerText(result, text))
  }
  useEffect(() => {
    if (!added) return
    const timer = setTimeout(() => setCollapsed(true), 3500)
    return () => clearTimeout(timer)
  }, [added])
  if (added && collapsed) return null
  if (!added && (places === undefined || options === null)) return null
  const title = station
    ? (ru ? 'АЗС примерно через ' : 'Fuel stop in about ') + distance(station.metres)
    : ru
      ? 'Нужна заправка'
      : 'Fuel stop needed'
  if (collapsed)
    return (
      <button className="fuel-hint fuel-mini" onClick={() => setCollapsed(false)}>
        ⛽ {title}
      </button>
    )
  return (
    <section className="fuel-hint" aria-live="polite">
      <div>
        <strong>⛽ {added ? text.destinations.done.addStop : title}</strong>
        {!added && (
          <p>
            {ru ? 'До цели' : 'Destination'} {distance(left)} · {ru ? 'Запас хода' : 'Range'} {distance(range * 1000)}
          </p>
        )}
        {!station && !added && (
          <p>{ru ? 'Не удалось подобрать АЗС по пути' : 'No suitable station found along the route'}</p>
        )}
        {error && <p role="alert">{error}</p>}
      </div>
      {!added && station && (
        <button className="fuel-add" disabled={busy} onClick={add}>
          {busy ? '…' : ru ? 'Добавить в маршрут' : text.destinations.addStop}
        </button>
      )}
      <button className="fuel-hide" aria-label={ru ? 'Свернуть' : 'Minimize'} onClick={() => setCollapsed(true)}>
        ×
      </button>
    </section>
  )
}
