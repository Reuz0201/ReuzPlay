export function scheduledBrightness(minutes: number) {
  const time = ((minutes % 1440) + 1440) % 1440
  return time >= 22 * 60 || time < 7 * 60 + 30 ? 0.5 : 1
}
