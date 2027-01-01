import { MM, PT_PER_IN } from './types'

export const UNITS = { mm: MM, cm: 10 * MM, in: PT_PER_IN, pt: 1 } as const
const UNIT: Record<string, number> = UNITS

export function evalExpr(src: string, cur: number, unit: string): number | null {
  let s = src.trim().replace(/,/g, '.').replace(/[×x]/g, '*').replace(/−/g, '-').replace(/\s+/g, '')
  if (/^[+*/]/.test(s)) s = cur + s
  const toks = s.match(/\d*\.?\d+(?:mm|cm|pt|in|%)?|[-+*/()]/g) ?? []
  if (!s || toks.join('') !== s) return null
  let i = 0
  const expr = (): number => {
    let v = term()
    while (toks[i] === '+' || toks[i] === '-') v = toks[i++] === '+' ? v + term() : v - term()
    return v
  }
  const term = (): number => {
    let v = fac()
    while (toks[i] === '*' || toks[i] === '/') v = toks[i++] === '*' ? v * fac() : v / fac()
    return v
  }
  const fac = (): number => {
    const t = toks[i++]
    if (t === '-') return -fac()
    if (t === '(') {
      const v = expr()
      return toks[i++] === ')' ? v : NaN
    }
    const m = /^(\d*\.?\d+)(mm|cm|pt|in|%)?$/.exec(t ?? '')
    if (!m) return NaN
    const [, n = '', u] = m
    const [from, to] = [u && UNIT[u], UNIT[unit]]
    return from && to ? (+n * from) / to : +n
  }
  const v = expr()
  return i === toks.length && Number.isFinite(v) ? v : null
}

export const step = (e: { shiftKey: boolean; altKey: boolean }, int?: boolean) => (e.shiftKey ? 10 : e.altKey && !int ? 0.1 : 1)

export const round = (v: number, digits: number) => Math.round(v * 10 ** digits) / 10 ** digits

export const within = (v: number, min: number, max: number, per: number, digits: number) => Math.min(max, Math.max(min, round(v, digits) * per))

export const limits = (shown: number, min: number, max: number, per: number, digits: number) => [shown <= round(min / per, digits), shown >= round(max / per, digits)]
