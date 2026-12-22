/**
 * ReuzPlay: the other players' names over their dots on the map, drawn as map images (the map has no type of its own),
 * each when the map first asks for it: white on a dark pill, read on either appearance.
 */

/** The start of a name's image name (`icon-image` in style.ts): `player-name|<name>`. */
export const PLAYER_NAME_PREFIX = 'player-name|'
/** The most names shown at once: those nearest the middle of the map. */
export const NAMES_SHOWN = 30
/** The most characters of a name shown. */
const NAME_LENGTH = 24
const NAME_SIZE = 20
const PILL_HEIGHT = 30
const PILL_SIDE = 10

/** A name as it's shown: no control or invisible formatting characters, its spaces single, cut when long. */
export function shownName(name: string): string {
  const characters = [...name.replace(/\p{C}/gu, '').replace(/\s+/g, ' ').trim()]
  return characters.length > NAME_LENGTH ? `${characters.slice(0, NAME_LENGTH - 1).join('')}…` : characters.join('')
}

/** What a map image name is, if it's a player's name. */
export function parsePlayerName(imageId: string): string | null {
  return imageId.startsWith(PLAYER_NAME_PREFIX) ? imageId.slice(PLAYER_NAME_PREFIX.length) : null
}

/** A name as pixels, for `map.addImage(…, { pixelRatio })`. */
export function drawPlayerName(
  name: string,
  pixelRatio: number,
  fontFamily: string,
): { width: number; height: number; data: Uint8Array } {
  const font = `600 ${NAME_SIZE}px ${fontFamily}`
  const canvas = document.createElement('canvas')
  const context = canvas.getContext('2d')
  if (context) context.font = font
  const textWidth = context?.measureText(name).width ?? 0
  const width = Math.ceil(textWidth + PILL_SIDE * 2)
  // (Sizing the canvas clears its state: the font is set again.)
  canvas.width = Math.ceil(width * pixelRatio)
  canvas.height = Math.ceil(PILL_HEIGHT * pixelRatio)
  if (!context) {
    return { width: canvas.width, height: canvas.height, data: new Uint8Array(canvas.width * canvas.height * 4) }
  }
  context.scale(pixelRatio, pixelRatio)
  context.fillStyle = 'rgb(20 22 26 / 0.78)'
  context.beginPath()
  context.roundRect(0, 0, width, PILL_HEIGHT, PILL_HEIGHT / 2)
  context.fill()
  context.font = font
  context.textBaseline = 'middle'
  context.fillStyle = '#fff'
  context.fillText(name, PILL_SIDE, PILL_HEIGHT / 2 + 1)
  const pixels = context.getImageData(0, 0, canvas.width, canvas.height)
  return { width: canvas.width, height: canvas.height, data: new Uint8Array(pixels.data.buffer) }
}
