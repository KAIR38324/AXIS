// UTC is only the serial representation of a civil day. Never add 24h to a local timestamp.
const ms = 86400000
export const serial = (day: string) => Date.parse(day + 'T00:00:00Z') / ms
export const iso = (day: number) => new Date(Math.floor(day) * ms).toISOString().split('T')[0]
export function today() {
  const now = new Date()
  return iso((now.valueOf() - now.getTimezoneOffset() * 60000) / ms)
}

export const scales = { 日: 59, 周: 24, 月: 17, 季度: 6, 年: 2 }
export type Scale = keyof typeof scales
export const scaleOf = (step: number): Scale =>
  step >= 39 ? '日' : step >= 20 ? '周' : step >= 10 ? '月' : step >= 3 ? '季度' : '年'

export type Position = { origin: number; step: number; anchor?: string }

// x is relative to the actual, visible time grid. Keep the sub-day fraction
// through every transform, including when the native scroll offset is integral.
export function createAxis(position: Position, scroll: number, update: (p: Position) => void) {
  const { origin, step } = position
  const point = (x: number) => origin + (scroll + x) / step
  function dayAt(x: number): string {
    return iso(point(x))
  }
  function zoomAt(x: number, ratio: number): void {
    const next = Math.min(96, Math.max(1, step * ratio))
    update({ origin: point(x) - (scroll + x) / next, step: next, anchor: dayAt(x) })
  }
  return { step, dayAt, zoomAt, point, left: (day: number) => (day - origin) * step - scroll }
}
