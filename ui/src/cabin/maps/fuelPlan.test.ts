import { describe, expect, it } from 'vitest'
import { scheduledBrightness } from '../state/brightnessSchedule'
import { fuelStations, candidates, needsFuel, pickStation } from './fuelPlan'
import { toLngLat } from './projection'
import type { Destination } from './places'
import type { RouteNode } from './route'

const place = (x: number, z = 0): Destination => ({ kind: 'fuel', node: String(x), at: toLngLat(x, z) })
const stops = [50, 247, 299, 320].map((km) => ({ place: place(km), remaining: (684 - km) * 1000, off: 0 }))
describe('fuel planning', () => {
  it('reserves 15 percent and avoids long detours', () => {
    const options = candidates(stops, 684000, 312, [])!
    expect(pickStation(options, [], 19, 312)?.metres).toBe(247000)
    expect(pickStation(options, [900, 0], 19, 312)?.metres).toBe(50000)
  })
  it('handles sufficient and missing range and stops already planned', () => {
    for (const range of [0, NaN, Infinity, 684, 685]) expect(needsFuel(684000, range)).toBe(false)
    expect(candidates(stops, 684000, 312, [437000])).toBeNull()
    expect(candidates(stops, 684000, 40, [])).toEqual([])
    expect(candidates(stops, 684000, 55, [])?.[0].metres).toBe(50000)
  })
  it('uses GPS distances across scale changes and excludes passed and distant stations', () => {
    const nodes: RouteNode[] = [0, 1000, 2000].map((x) => ({ position: [x, 0], forward: [1, 0] }))
    const route = { nodes, distances: [22000, 19000, 0], paths: new Map(), shifts: new Map() }
    const stations = fuelStations(route, [place(500), place(1500), place(1700, 600)], 19)
    expect(stations).toHaveLength(2)
    const options = candidates(stations, 18000, 12, [])!
    expect(options).toHaveLength(1)
    expect(options[0].metres).toBeCloseTo(8500)
  })
})
it('switches brightness at 22:00 and 07:30 across days', () => {
  expect([1319, 1320, 1440, 1440 + 449, 1440 + 450, -1].map(scheduledBrightness)).toEqual([1, 0.5, 0.5, 0.5, 1, 0.5])
})
