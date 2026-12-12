import { expect, test } from 'vite-plus/test'
import { drawTo, gapAt, knotsIn, moveBy, moveEnd, panImage, penHandle, resizeTo, rotate, round } from './gesture'
import type { Node } from './model'

test('a rotate drag turns by the change since the last move about the centre on its page', () => {
  const drag = { c: { x: 110, y: 50 }, from: 0, by: 0, ids: ['a'], dx: 100 }
  expect(rotate(drag, { x: 110, y: 0 }, false)).toEqual({ by: 90, command: { type: 'turn', ids: ['a'], by: 90, about: [10, 50] } })
  expect(rotate({ ...drag, by: 90 }, { x: 110, y: 0 }, false).command).toBeNull()
  const across = rotate({ ...drag, by: 170 }, { x: 60, y: 51 }, false).command
  expect(across?.type === 'turn' && across.by).toBeCloseTo(11.15, 1)
  expect(rotate(drag, { x: 160, y: 40 }, true).by).toBe(15)
})

test('a radius drag rounds one corner with ctrl and all of them without, within half the box', () => {
  const drag = { start: { x: 0, y: 0 }, id: 'r', box: { w: 40, h: 20 }, radii: [2, 2, 2, 2], index: 0, turn: 0 }
  expect(round(drag, { x: 6, y: 6 }, false)).toEqual({ type: 'set', id: 'r', radius: 8, corners: [] })
  expect(round(drag, { x: 100, y: 100 }, true)).toEqual({ type: 'set', id: 'r', corners: [10, 2, 2, 2] })
  expect(round(drag, { x: -100, y: -100 }, false)).toMatchObject({ radius: 0 })
})

test('a line end follows the pointer, snaps to 45 degrees with shift and lands on its page', () => {
  const drag = {
    start: { x: 100, y: 0 },
    id: 'l',
    ends: [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
    ] as [{ x: number; y: number }, { x: number; y: number }],
    index: 1 as const,
    dx: 0,
  }
  expect(moveEnd(drag, { x: 50, y: 30 }, false)).toEqual({ type: 'setPath', id: 'l', path: [0, 0, 0, 1, 50, 30] })
  const [, , , , x = 0, y = 0] = (moveEnd(drag, { x: 100, y: 10 }, true) as { path: number[] }).path
  expect(y).toBeCloseTo(0)
  expect(x).toBeCloseTo(Math.hypot(100, 10))
  expect(moveEnd({ ...drag, dx: 20 }, { x: 100, y: 0 }, false)).toMatchObject({ path: [0, -20, 0, 1, 80, 0] })
})

test('a gap drag never goes below zero', () => {
  expect(gapAt(4, 'x', { x: 0, y: 0 }, { x: 6, y: 9 })).toBe(10)
  expect(gapAt(4, 'y', { x: 0, y: 0 }, { x: 6, y: -9 })).toBe(0)
})

test('a draw drag spans a frame from its start, square with shift and centred with alt', () => {
  const drag = { start: { x: 10, y: 10 }, id: 'n', dx: 0, line: false }
  expect(drawTo(drag, { x: 40, y: 20 }, { shift: false, alt: false })).toEqual({ type: 'setFrame', id: 'n', x: 10, y: 10, w: 30, h: 10 })
  expect(drawTo(drag, { x: 40, y: 20 }, { shift: true, alt: false })).toMatchObject({ w: 30, h: 30 })
  expect(drawTo(drag, { x: 40, y: 20 }, { shift: false, alt: true })).toMatchObject({ x: -20, y: 0, w: 60, h: 20 })
  expect(drawTo({ ...drag, dx: 100 }, { x: 0, y: 0 }, { shift: false, alt: false })).toMatchObject({ x: -100, w: 10 })
  expect(drawTo({ ...drag, line: true }, { x: 30, y: 12 }, { shift: true, alt: false })).toMatchObject({ type: 'setPath', path: [0, 10, 10, 1, expect.closeTo(10 + Math.hypot(20, 2), 5), expect.closeTo(10, 5)] })
})

test('an image drag moves the image inside its frame by the share of the frame, turned with it', () => {
  const node = { id: 'i', w: 100, h: 50, fills: [{ type: 'image', transform: [1, 0, 0, 1, 0, 0] }, { type: 'solid' }] } as unknown as Node
  const c = panImage({ start: { x: 0, y: 0 }, node, turn: 0 }, { x: 10, y: 5 })
  expect(c).toEqual({ type: 'set', id: 'i', fills: [{ type: 'image', transform: [1, 0, 0, 1, 0.1, 0.1] }, { type: 'solid' }] })
  const turned = panImage({ start: { x: 0, y: 0 }, node, turn: 90 }, { x: 10, y: 0 })
  expect(turned.type === 'set' && turned.fills?.[0]?.type === 'image' && turned.fills[0].transform[5]).toBeCloseTo(0.2)
})

test('a move drag locks an axis with shift and snaps to a line within the tolerance', () => {
  const box = { x: 0, y: 0, w: 10, h: 10 }
  const lines = { x: [{ at: 50, from: 0, to: 100 }], y: [] }
  const m = { box, lines, others: [], free: true, tolerance: 2 }
  expect(moveBy(m, { x: 39, y: 3 }, false)).toMatchObject({ dx: 40, dy: 3 })
  expect(moveBy(m, { x: 39, y: 3 }, true)).toMatchObject({ dx: 40, dy: 0 })
  expect(moveBy({ ...m, free: false }, { x: 39, y: 3 }, false)).toMatchObject({ dx: 39, dy: 3, guides: [] })
  expect(moveBy(m, { x: 30, y: 3 }, false).dx).toBe(30)
})

test('a resize drag snaps a free edge, keeps the ratio when asked and reports the scale', () => {
  const box = { x: 0, y: 0, w: 100, h: 50 }
  const drag = { start: { x: 100, y: 50 }, box, handle: 'se', frames: [box], turn: 0, own: 0, lines: { x: [{ at: 151, from: 0, to: 100 }], y: [] }, tolerance: 2 }
  expect(resizeTo(drag, { x: 150, y: 60 }, { alt: false, ratio: false })).toMatchObject({ boxes: [{ x: 0, y: 0, w: 151, h: 60 }], by: 1.2 })
  expect(resizeTo({ ...drag, handle: 'e' }, { x: 200, y: 60 }, { alt: false, ratio: false })).toMatchObject({ boxes: [{ w: 200, h: 50 }], by: 2 })
  const kept = resizeTo({ ...drag, handle: 'e' }, { x: 200, y: 50 }, { alt: false, ratio: true }).boxes[0]
  expect((kept?.w ?? 0) / (kept?.h ?? 1)).toBeCloseTo(2)
  expect(resizeTo({ ...drag, turn: 30 }, { x: 150, y: 60 }, { alt: false, ratio: false }).guides).toEqual([])
})

test('a knot marquee adds the knots inside it to the ones picked before', () => {
  const knot = (x: number, y: number) => ({ x, y, ix: x, iy: y, ox: x, oy: y })
  const contours = [{ knots: [knot(0, 0), knot(10, 10), knot(50, 50)], closed: false }]
  expect(knotsIn(contours, 0, { x: 5, y: 5, w: 10, h: 10 }, [[0, 2]])).toEqual([
    [0, 2],
    [0, 1],
  ])
  expect(knotsIn(contours, 100, { x: 105, y: 5, w: 10, h: 10 }, [[0, 1]])).toEqual([[0, 1]])
})

test('a pen drag pulls the handle of the last anchor', () => {
  const anchors = [
    { x: 0, y: 0, hx: 0, hy: 0 },
    { x: 10, y: 0, hx: 0, hy: 0 },
  ]
  const { anchors: next, command } = penHandle('p', anchors, { x: 10, y: 0 }, { x: 15, y: 5 })
  expect(next[1]).toEqual({ x: 10, y: 0, hx: 5, hy: 5 })
  expect(next[0]).toBe(anchors[0])
  expect(command).toMatchObject({ type: 'setPath', id: 'p' })
})
