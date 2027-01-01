import { CharSet } from '@antithesishq/bombadil/actions'
import { actions, extract, getFingerprint, weighted, type ActionTemplate } from '@antithesishq/bombadil/browser'
import { clicks, inputs, scroll } from '@antithesishq/bombadil/browser/defaults/actions'
import { page } from './page.ts'
import * as probes from './probes.ts'

const canvas = extract(({ document }) => {
  const el = document.querySelector('.canvas')
  if (!el || document.querySelector('dialog:modal')) return null
  const { x, y, width, height } = el.getBoundingClientRect()
  return { fingerprint: getFingerprint(el), x, y, width, height }
})
const between = (from: number, to: number): [number, number] => [from, to]
const area = () => {
  const c = canvas.current
  if (!c) return null
  const point = { x: between(c.x + c.width * 0.15, c.x + c.width * 0.85), y: between(c.y + c.height * 0.1, c.y + c.height * 0.9) }
  return { fingerprint: c.fingerprint, point }
}
const scrubs = extract(({ document }) =>
  [...document.querySelectorAll('.field-label.scrubs, .panel-resize, [role=treeitem] .layer-name')].flatMap((el) => {
    const r = el.getBoundingClientRect()
    return r.x > 0 && r.y > 0 && r.bottom < innerHeight ? [{ x: r.x + r.width / 2, y: r.y + r.height / 2 }] : []
  }),
)
const typing = extract(({ document }) => !!document.activeElement?.matches('input, textarea'))

const onCanvas = actions(() => {
  const a = area()
  return a ? [{ Click: a }, { Click: a }, { DoubleClick: a }] : []
})
const GRID = Array.from({ length: 48 }, (_, i) => ({ x: ((i * 7) % 48) / 48, y: ((i * 11) % 48) / 48 }))
const drag = (from: { x: number; y: number }, to: { x: number; y: number }) => ({ MouseDrag: { from, to, steps: between(2, 5), delayMillis: 4 } })
const drags = actions((): ActionTemplate[] => {
  const c = canvas.current
  const over = c ? GRID.map(({ x, y }) => ({ x: c.x + c.width * (0.1 + 0.8 * x), y: c.y + c.height * (0.1 + 0.8 * y) })) : []
  return over.flatMap((from, i) => [1, 5, 13].map((k) => drag(from, over[(i + k) % over.length]!)))
})
const scrubbing = actions(() => scrubs.current.flatMap((from) => [-50, 20].map((by) => drag(from, { x: Math.max(0, from.x + by), y: Math.max(0, from.y + by / 2) }))))

const A = 'A'.charCodeAt(0)
const PLAIN = [9, 13, 27, 8, 46, 37, 38, 39, 40, 33, 34, 35, 36, 190, 191, 113, 117, ...[...'VFROLYSPTI'].map((c) => c.charCodeAt(0))]
const RELOADS = new Set(['W', 'N', 'T', 'R', 'O', 'S', 'P', 'Q', 'J', 'U'].map((c) => c.charCodeAt(0)))
const letters = Array.from({ length: 26 }, (_, i) => A + i)
const plain = actions(() => PLAIN.map((code) => ({ PressKey: { code } })))
const shifted = actions(() => [9, 13, 37, 38, 39, 40, 49, 50, ...letters].map((code) => ({ PressKey: { code, shift: true } })))
const chords = actions(() => [
  ...[...letters, 219, 221, 187, 189, 188].filter((c) => !RELOADS.has(c)).flatMap((code) => [false, true].map((shift) => ({ PressKey: { code, shift, ctrl: true } }))),
  ...[...letters].flatMap((code) => [{ PressKey: { code, alt: true } }, { PressKey: { code, ctrl: true, alt: true } }]),
  ...[49, 50].map((code) => ({ PressKey: { code, alt: true } })),
])

const words = CharSet.union(CharSet.fromLiterals('ä', 'Ö', 'ß', '\u0308', '\u0301', 'é', ' ', '-', 'fi', '漢', '👍', 'ש'), CharSet.fromRange(97, 122), CharSet.fromRange(48, 57))
const text = actions(() => (typing.current ? [{ TypeText: { text: { CharSet: words } } }, { TypeText: { text: { Regexp: '-?[0-9]{1,4}([.,][0-9])?( ?(mm|pt|px|%)|[*/+-][0-9])?' } } }] : []))

const views = actions(() => [{ SetViewport: { width: 1280, height: 800 } }, { SetViewport: { width: 700, height: 500 } }, { SetViewport: { width: 1700, height: 1000 } }])
const back = extract(({ navigationHistory }) => !!navigationHistory.back.at(-1)?.url.startsWith('http'))
const travel = actions(() => ['Reload', 'Forward', ...(back.current ? ['Back' as const] : [])])

const dragged = extract(() => !!page.gesture)
const open = extract(({ document }) => !!document.querySelector('dialog:modal'))
const check = (probe: (count: number) => ActionTemplate[], count: number) => actions(() => (open.current ? [] : probe(count)))
const inside = (probe: (count: number) => ActionTemplate[], count: number) => actions(() => (open.current ? probe(count) : []))

export const user = weighted([
  [30, clicks],
  [12, inputs],
  [4, scroll],
  [22, onCanvas],
  [18, drags],
  [6, scrubbing],
  [14, plain],
  [5, shifted],
  [12, chords],
  [10, text],
  [1, views],
  [1, travel],
  [2, check(probes.pasteText, 7)],
  [1, check(probes.pasteImage, 6)],
  [2, check(probes.wheel, 6)],
  [3, actions(() => probes.fill(300))],
  [2, check(probes.drop, 30)],
  [1, actions(() => ['Wait'])],
])

export const proof = weighted([
  [6, check(probes.undo, 6)],
  [60, actions(() => (dragged.current && !open.current ? probes.step(1) : []))],
  [4, check(probes.interrupt, 1)],
  [1, check(probes.blurred, 1)],
  [4, check(probes.leave, 60)],
  [4, check(probes.escape, 60)],
  [5, check(probes.takes, 1)],
  [30, inside(probes.behind, 8)],
  [30, inside(probes.closes, 1)],
  [4, check(probes.closes, 1)],
  [3, check(probes.preview, 5)],
  [2, check(probes.menu, 60)],
  [5, check(probes.locked, 4)],
  [14, check(probes.command, 360)],
  [4, check(probes.reopen, 8)],
  [3, check(probes.quickExport, 1)],
  [3, check(probes.reload, 1)],
])
