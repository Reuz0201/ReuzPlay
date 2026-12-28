import { placesAhead } from './alongRoute'
import type { Destination } from './places'
import { routeSpans, type RouteNode, type Point } from './route'

interface Route {
  nodes: RouteNode[]
  distances: number[]
  paths: ReadonlyMap<number, Point[]>
  shifts: ReadonlyMap<number, number>
}

export interface Station {
  place: Destination
  remaining: number
  off: number
}

// Project once per GPS route. Interpolate the GPS distances rather than multiplying the
// entire route by one map scale (the scale changes inside cities).
export function fuelStations(route: Route, places: Destination[], scale: number): Station[] {
  const { nodes, distances, paths, shifts } = route
  if (nodes.length < 2 || distances.length !== nodes.length) return []
  const spans = routeSpans(nodes, paths, shifts)
  const start = { span: 0, index: 0, at: spans[0][0], distance: 0 }
  const ahead = placesAhead(
    places.filter((p) => p.kind === 'fuel' && p.node),
    spans,
    start,
  )
  const ends = [0]
  let length = 0
  for (const points of spans) {
    for (let i = 1; i < points.length; i++)
      length += Math.hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1])
    ends.push(length)
  }
  let i = 0
  const stations: Station[] = []
  for (const { place, along, off } of ahead) {
    if (off > 250) continue
    while (i + 2 < ends.length && ends[i + 1] < along) i++
    const fraction = Math.min(1, (along - ends[i]) / Math.max(0.001, ends[i + 1] - ends[i]))
    const remaining = distances[i] + fraction * (distances[i + 1] - distances[i])
    if (Number.isFinite(remaining) && remaining >= 0) stations.push({ place, remaining, off: off * scale })
  }
  return stations
}

export function needsFuel(left: number, rangeKm: number) {
  return Number.isFinite(left) && Number.isFinite(rangeKm) && rangeKm > 0 && left > rangeKm * 1000
}

export function candidates(stations: Station[], left: number, rangeKm: number, stops: number[]) {
  if (!needsFuel(left, rangeKm)) return []
  const range = rangeKm * 1000
  const reachable = stations
    .map((s) => ({ ...s, metres: left - s.remaining + s.off }))
    .filter((s) => s.remaining < left && s.metres < range)
  if (reachable.some((s) => stops.some((stop) => Math.abs(stop - s.remaining) < 500))) return null
  const safe = reachable.filter((s) => s.metres <= range * 0.85)
  return (safe.length ? safe : reachable)
    .sort((a, b) => (safe.length ? b.metres - a.metres : a.metres - b.metres))
    .slice(0, 5)
}

export function pickStation(
  options: NonNullable<ReturnType<typeof candidates>>,
  seconds: (number | null)[],
  scale: number,
  rangeKm: number,
) {
  // Budget extra driving at 80 km/h when a detour estimate is available.
  const ranked = options
    .map((s, i) => {
      const extra = (Math.max(0, seconds[i] ?? 0) * scale * 80) / 3.6
      const cost = s.metres + extra
      return { ...s, cost, score: s.metres - extra * 2 - s.off * 2 }
    })
    .filter((s) => s.cost < rangeKm * 1000)
  const safe = ranked.filter((s) => s.cost <= rangeKm * 850)
  return safe.length ? safe.sort((a, b) => b.score - a.score)[0] : ranked.sort((a, b) => a.cost - b.cost)[0]
}
