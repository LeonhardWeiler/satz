import type { Point } from './editor'
import { rect, resized, spin } from './handles'
import type { Command, Node } from './model'
import type { At, Contour } from './vector'
import { penPath, type Anchor } from './pen'
import type { Box } from './renderer'
import { equals, guides, measure, nearest, snap, spacings, type Guide, type Lines, type Measure } from './snap'

export function angle(c: Point, p: Point) {
  return (Math.atan2(c.y - p.y, p.x - c.x) * 180) / Math.PI
}

function snap45(dx: number, dy: number) {
  const a = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4)
  const d = Math.hypot(dx, dy)
  return [Math.cos(a) * d, Math.sin(a) * d] as const
}

export type Rotating = { c: Point; from: number; by: number; ids: string[]; dx: number }

export function rotate(drag: Rotating, p: Point, shift: boolean): { by: number; command: Command | null } {
  const raw = angle(drag.c, p) - drag.from
  const by = shift ? Math.round(raw / 15) * 15 : raw
  const step = ((((by - drag.by) % 360) + 540) % 360) - 180
  return { by, command: drag.ids.length && step ? { type: 'turn', ids: drag.ids, by: step, about: [drag.c.x - drag.dx, drag.c.y] } : null }
}

export type Rounding = { start: Point; id: string; box: { w: number; h: number }; radii: number[]; index: number; turn: number }

export function round(drag: Rounding, p: Point, each: boolean): Command {
  const i = drag.index
  const [sx, sy] = [i === 1 || i === 2 ? -1 : 1, i < 2 ? 1 : -1]
  const d = spin({ x: p.x - drag.start.x, y: p.y - drag.start.y }, -drag.turn)
  const r = Math.max(0, Math.min((drag.radii[i] ?? 0) + (d.x * sx + d.y * sy) / 2, drag.box.w / 2, drag.box.h / 2))
  const corners = drag.radii.map((v, j) => (j === i ? r : v))
  return { type: 'set', id: drag.id, ...(each ? { corners } : { radius: r, corners: [] }) }
}

export type LineEnd = { start: Point; id: string; ends: [Point, Point]; index: 0 | 1; dx: number }

export function moveEnd(drag: LineEnd, p: Point, shift: boolean): Command {
  const [from, fixed] = drag.index ? [drag.ends[1], drag.ends[0]] : drag.ends
  let dx = from.x + p.x - drag.start.x - fixed.x
  let dy = from.y + p.y - drag.start.y - fixed.y
  if (shift) [dx, dy] = snap45(dx, dy)
  const moved = { x: fixed.x + dx, y: fixed.y + dy }
  const [a, b] = drag.index ? [fixed, moved] : [moved, fixed]
  return { type: 'setPath', id: drag.id, path: [0, a.x - drag.dx, a.y, 1, b.x - drag.dx, b.y] }
}

export const gapAt = (gap: number, axis: 'x' | 'y', start: Point, p: Point) => Math.max(0, gap + p[axis] - start[axis])

export type Drawing = { start: Point; id: string; dx: number; line: boolean }

export function drawTo(drag: Drawing, to: Point, keys: { shift: boolean; alt: boolean }): Command {
  let dx = to.x - drag.start.x
  let dy = to.y - drag.start.y
  if (drag.line) {
    if (keys.shift) [dx, dy] = snap45(dx, dy)
    const [x, y] = [drag.start.x - drag.dx, drag.start.y]
    return { type: 'setPath', id: drag.id, path: [0, x, y, 1, x + dx, y + dy] }
  }
  if (keys.shift) {
    const d = Math.max(Math.abs(dx), Math.abs(dy))
    dx = Math.sign(dx || 1) * d
    dy = Math.sign(dy || 1) * d
  }
  const a = keys.alt ? { x: drag.start.x - dx, y: drag.start.y - dy } : drag.start
  const r = rect(a, { x: drag.start.x + dx, y: drag.start.y + dy })
  return { type: 'setFrame', id: drag.id, ...r, x: r.x - drag.dx }
}

export function panImage(drag: { start: Point; node: Node; turn: number }, p: Point): Command {
  const d = spin({ x: p.x - drag.start.x, y: p.y - drag.start.y }, -drag.turn)
  const { id, fills, w, h } = drag.node
  const moved = (t: number[]) => t.map((v, k) => (k === 4 ? v + d.x / w : k === 5 ? v + d.y / h : v))
  return { type: 'set', id, fills: fills.map((f) => (f.type === 'image' ? { ...f, transform: moved(f.transform) } : f)) }
}

export type Moving = { box: Box; lines: Lines; others: Box[]; free: boolean; tolerance: number }

export function moveBy(m: Moving, d: Point, shift: boolean): { dx: number; dy: number; guides: Guide[]; measures: Measure[] } {
  let { x: dx, y: dy } = d
  const lock = shift ? (Math.abs(dx) > Math.abs(dy) ? 'y' : 'x') : undefined
  if (lock === 'y') dy = 0
  if (lock === 'x') dx = 0
  const { box: b, lines, others } = m
  const xs = (v: number) => (lock === 'x' ? [] : [b.x + v, b.x + v + b.w / 2, b.x + v + b.w])
  const ys = (v: number) => (lock === 'y' ? [] : [b.y + v, b.y + v + b.h / 2, b.y + v + b.h])
  if (m.free) {
    const by = (axis: 'x' | 'y', values: number[]) => {
      const line = snap(values, lines[axis], m.tolerance)
      const [first] = values
      if (first === undefined) return line
      const gap = snap(
        [first],
        spacings({ ...b, x: b.x + dx, y: b.y + dy }, others, axis).map((at) => ({ at, from: 0, to: 0 })),
        m.tolerance,
      )
      return gap && (!line || Math.abs(gap) < Math.abs(line)) ? gap : line
    }
    dx += by('x', xs(dx))
    dy += by('y', ys(dy))
  }
  const moved = { ...b, x: b.x + dx, y: b.y + dy }
  const all = [...nearest(moved, others).flatMap((o) => measure(moved, o)), ...equals(moved, others, 'x'), ...equals(moved, others, 'y')]
  return {
    dx,
    dy,
    guides: m.free ? guides(moved, lines, xs(dx), ys(dy)) : [],
    measures: [...new Map(all.map((x) => [`${x.x1} ${x.y1} ${x.x2} ${x.y2}`, x])).values()],
  }
}

export const spun = <T extends Box>(b: T, by: number): T => {
  const c = spin({ x: b.x + b.w / 2, y: b.y + b.h / 2 }, by)
  return { ...b, x: c.x - b.w / 2, y: c.y - b.h / 2 }
}

const around = (boxes: Box[]): Box => {
  const x = Math.min(...boxes.map((b) => b.x))
  const y = Math.min(...boxes.map((b) => b.y))
  return { x, y, w: Math.max(...boxes.map((b) => b.x + b.w)) - x, h: Math.max(...boxes.map((b) => b.y + b.h)) - y }
}

export type Resizing = { start: Point; box: Box; handle: string; frames: Box[]; turn: number; own: number; lines: Lines; tolerance: number }

export function resizeTo(drag: Resizing, p: Point, keys: { alt: boolean; ratio: boolean }): { boxes: Box[]; guides: Guide[]; by: number } {
  const d = spin({ x: p.x - drag.start.x, y: p.y - drag.start.y }, -drag.turn)
  const { box: b, handle: h, lines, own } = drag
  const edge = (side: string, at: number) => (h.includes(side) ? [at] : [])
  if (!drag.turn) {
    d.x += snap([...edge('w', b.x + d.x), ...edge('e', b.x + b.w + d.x)], lines.x, drag.tolerance)
    d.y += snap([...edge('n', b.y + d.y), ...edge('s', b.y + b.h + d.y)], lines.y, drag.tolerance)
  }
  const turned = resized(
    b,
    h,
    d,
    { altKey: keys.alt, shiftKey: keys.ratio },
    drag.frames.map((f) => spun(f, -own)),
  )
  const r = around(turned)
  return {
    boxes: turned.map((f) => spun(f, own)),
    guides: drag.turn ? [] : guides(r, lines, [...edge('w', r.x), ...edge('e', r.x + r.w)], [...edge('n', r.y), ...edge('s', r.y + r.h)]),
    by: h === 'e' || h === 'w' ? r.w / b.w : r.h / b.h,
  }
}

export function knotsIn(contours: Contour[], dx: number, m: Box, base: At[]): At[] {
  const inside = contours.flatMap(({ knots }, c) => knots.flatMap((k, i): At[] => (k.x + dx >= m.x && k.x + dx <= m.x + m.w && k.y >= m.y && k.y <= m.y + m.h ? [[c, i]] : [])))
  return [...base.filter((a) => !inside.some((b) => a[0] === b[0] && a[1] === b[1])), ...inside]
}

export function penHandle(id: string, anchors: Anchor[], start: Point, p: Point): { anchors: Anchor[]; command: Command } {
  const last = anchors.at(-1)
  const next = last ? [...anchors.slice(0, -1), { ...last, hx: p.x - start.x, hy: p.y - start.y }] : anchors
  return { anchors: next, command: { type: 'setPath', id, path: penPath(next, false) } }
}
