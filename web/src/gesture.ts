import type { Point } from './editor'
import { spin } from './handles'
import type { Command } from './model'

export function angle(c: Point, p: Point) {
  return (Math.atan2(c.y - p.y, p.x - c.x) * 180) / Math.PI
}

export function snap45(dx: number, dy: number) {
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
