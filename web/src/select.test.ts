import { expect, test } from 'vite-plus/test'
import { marqueed, pick, span, step } from './select'
import { rect as box } from './handles'
import type { Layout, Node, Style } from './model'

const style: Style = {
  fills: [],
  strokes: [],
  strokeWeight: 1,
  strokeAlign: 'inside',
  strokeSides: [],
  join: 'miter',
  cap: 'none',
  lineStyle: 'solid',
  arrowStart: false,
  arrowEnd: false,
  opacity: 1,
  blend: 'normal',
  effects: [],
  mask: false,
  overprintFill: false,
  overprintStroke: false,
  constraints: { horizontal: 'min', vertical: 'min' },
}
const layout: Layout = {
  direction: 'none',
  gap: 0,
  paddingTop: 0,
  paddingRight: 0,
  paddingBottom: 0,
  paddingLeft: 0,
  alignMain: 'start',
  alignCross: 'start',
  sizing: { horizontal: 'fixed', vertical: 'fixed' },
  absolute: false,
}
const base = (id: string) => ({
  id,
  name: id,
  x: 0,
  y: 0,
  w: 1,
  h: 1,
  modes: {},
  activeModes: {},
  bindings: {},
  hidden: false,
  locked: false,
  keepRatio: false,
  rotation: 0,
  wrap: 'none' as const,
  wrapOffsetX: 0,
  wrapOffsetY: 0,
  bounds: [0, 0, 1, 1] as [number, number, number, number],
  ...style,
  ...layout,
})
const rect = (id: string): Node => ({ ...base(id), kind: 'shape', shape: 'rect', radius: 0, corners: [] })
const group = (id: string, children: Node[]): Node => ({ ...base(id), kind: 'group', children })
const frame = (id: string, children: Node[]): Node => ({ ...base(id), kind: 'frame', clip: true, radius: 0, corners: [], children })

const tree = [frame('f', [group('g', [rect('a'), rect('b')])]), group('h', [group('i', [rect('c')])])]

test('a click selects the outermost group, passing through frames', () => {
  expect(pick(tree, ['f', 'g', 'a'], [], 'click')).toBe('g')
  expect(pick(tree, ['h', 'i', 'c'], [], 'click')).toBe('h')
  expect(pick(tree, ['f'], [], 'click')).toBe('f')
  expect(pick(tree, [], ['a'], 'click')).toBeUndefined()
})

test('a click next to a selected layer stays at its depth', () => {
  expect(pick(tree, ['f', 'g', 'b'], ['a'], 'click')).toBe('b')
  expect(pick(tree, ['h', 'i', 'c'], ['a'], 'click')).toBe('h')
})

test('a double click enters the selected group', () => {
  expect(pick(tree, ['h', 'i', 'c'], ['h'], 'double')).toBe('i')
  expect(pick(tree, ['h', 'i', 'c'], ['i'], 'double')).toBe('c')
  expect(pick(tree, ['h', 'i', 'c'], [], 'double')).toBe('h')
})

test('ctrl click selects the deepest layer', () => {
  expect(pick(tree, ['h', 'i', 'c'], [], 'deep')).toBe('c')
})

test('shift click fills up to a layer before or after the selection and drops those after one among it', () => {
  const list = ['0', '1', '2', '3', '4', '5', '6']
  const sorted = (sel: string[] | null) => sel?.toSorted()
  expect(sorted(span(list, ['1', '2', '3', '4'], '6'))).toEqual(['1', '2', '3', '4', '5', '6'])
  expect(sorted(span(list, ['1', '2', '3', '4', '5', '6'], '2'))).toEqual(['1', '2'])
  expect(sorted(span(list, ['1', '2'], '0'))).toEqual(['0', '1', '2'])
  expect(sorted(span(list, ['1', '2', '3', '4'], '2'))).toEqual(['1', '2'])
  expect(sorted(span(list, ['x', '1', '3'], '5'))).toEqual(['1', '3', '4', '5', 'x'])
  expect(span(list, ['3'], '5')?.at(-1)).toBe('5')
  expect(span(list, ['x'], '5')).toBeNull()
})

test('a step grows the selection away from its start and shrinks it back', () => {
  const list = ['0', '1', '2', '3', '4']
  expect(step(list, ['2'], '2', '3')).toEqual(['2', '3'])
  expect(step(list, ['2', '3'], '3', '2')).toEqual(['2'])
  expect(step(list, ['2', '1', '0'], '0', '1')).toEqual(['2', '1'])
  expect(step(list, ['0'], '2', '3')).toEqual(['0', '1', '2', '3'])
  expect(step(list, ['0'], '0', '0')).toEqual(['0'])
  expect(step(list, [], '0', '1')).toEqual(['1'])
})

test('a marquee picks by the rotated outline and inside the parent it starts in', () => {
  const at = (n: Node, x: number, y: number, w: number, h: number, more: Partial<Node> = {}) => ({ ...n, x, y, w, h, ...more }) as Node
  const spun = at(rect('spun'), 0, 0, 10, 10, { rotation: 45 })
  const g = at(group('g', [at(rect('a'), 20, 0, 10, 10), at(rect('b'), 40, 0, 10, 10)]), 20, 0, 30, 10)
  const f = at(frame('f', [at(rect('c'), 60, 0, 10, 10), at(rect('d'), 80, 0, 10, 10), at(rect('e'), 60, 20, 10, 10, { locked: true })]), 60, 0, 30, 30)
  const shut = at(group('shut', [at(rect('s'), 100, 0, 10, 10)]), 100, 0, 30, 10, { locked: true })
  const nodes = [spun, g, f, shut]
  const sweep = (x0: number, y0: number, x1: number, y1: number) => marqueed(nodes, { x: x0, y: y0 }, box({ x: x0, y: y0 }, { x: x1, y: y1 }), (n) => n)
  expect(sweep(0, 0, 1, 1)).toEqual([])
  expect(sweep(-3, 4, -1, 6)).toEqual(['spun'])
  expect(sweep(15, -5, 25, 5)).toEqual(['g'])
  expect(sweep(35, 5, 45, 8)).toEqual(['b'])
  expect(sweep(55, -5, 75, 25)).toEqual(['c'])
  expect(sweep(55, -5, 95, 35)).toEqual(['f'])
  expect(sweep(88, 35, 85, 25)).toEqual(['f'])
  expect(sweep(115, 5, 125, 8)).toEqual([])
})
