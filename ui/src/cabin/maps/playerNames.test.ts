import { describe, expect, it } from 'vitest'
import { parsePlayerName, PLAYER_NAME_PREFIX, shownName } from './playerNames'

describe("the other players' names", () => {
  it('are shown without invisible characters, and cut when long', () => {
    expect(shownName('  Ivan \u202e\u0007  Driver ')).toBe('Ivan Driver')
    expect([...shownName('x'.repeat(60))]).toHaveLength(24)
    expect(shownName('Вася из Convoy')).toBe('Вася из Convoy')
  })

  it('are read back from their image names, whatever is in them', () => {
    expect(parsePlayerName(`${PLAYER_NAME_PREFIX}a|b`)).toBe('a|b')
    expect(parsePlayerName('place-fuel|a')).toBeNull()
  })
})
