import type { Editor } from './editor'
import type { IconName } from './icons'
import type { Alignment, BooleanOp, Node } from './model'
import { neighbours } from './snap'
import { LEAST_ALIGNED } from './types'

export const BOOLEANS: [BooleanOp, string, IconName, string][] = [
  ['union', 'Union', 'union', 'Ctrl Alt U'],
  ['subtract', 'Subtract', 'subtract', 'Ctrl Alt S'],
  ['intersect', 'Intersect', 'intersect', 'Ctrl Alt I'],
  ['exclude', 'Exclude', 'exclude', 'Ctrl Alt X'],
]

export const combinable = (editor: Editor) => editor.selection.length > 1 && editor.selected().every((n) => n.kind === 'shape')

export function combine(editor: Editor, op: BooleanOp) {
  if (combinable(editor)) editor.set({ selection: editor.apply({ type: 'boolean', ids: editor.selection, op }) })
}

export type Align = Alignment
export const least = (how: Align): number => (LEAST_ALIGNED as Partial<Record<Align, number>>)[how] ?? 1
export const alignId = (how: Align) => `align${how[0]!.toUpperCase()}${how.slice(1)}` as `align${Capitalize<Align>}`

export const ALIGNS: [Align, string, IconName, string][] = [
  ['left', 'Align left', 'alignLeftEdges', 'Alt A'],
  ['center', 'Align horizontal centers', 'alignCenters', 'Alt H'],
  ['right', 'Align right', 'alignRightEdges', 'Alt D'],
  ['top', 'Align top', 'alignTopEdges', 'Alt W'],
  ['middle', 'Align vertical centers', 'alignMiddles', 'Alt V'],
  ['bottom', 'Align bottom', 'alignBottomEdges', 'Alt S'],
  ['distributeX', 'Distribute horizontal spacing', 'distributeX', 'Alt Shift H'],
  ['distributeY', 'Distribute vertical spacing', 'distributeY', 'Alt Shift V'],
  ['tidy', 'Tidy up', 'tidy', 'Ctrl Alt Shift T'],
]

export const frameOf = (editor: Editor, id?: string) => {
  let parent = id ? editor.nodes.get(id)?.parent : undefined
  while (parent?.kind === 'group') parent = editor.nodes.get(parent.id)?.parent
  return parent?.kind === 'frame' ? parent : undefined
}

export function align(editor: Editor, how: Align, layers = editor.selected()) {
  editor.apply({ type: 'align', ids: layers.map((n) => n.id), how })
}

export type Row = { axis: 'x' | 'y'; nodes: Node[]; gaps: number[] }

export function rowOf(editor: Editor): Row | null {
  const nodes = editor.selected()
  const parents = new Set(nodes.map((n) => editor.nodes.get(n.id)?.parent))
  const [parent] = parents
  if (nodes.length < 2 || parents.size > 1 || (parent?.kind === 'frame' && parent.direction !== 'none') || nodes.some((n) => n.locked || n.rotation)) return null
  for (const [x, w, y, h] of [
    ['x', 'w', 'y', 'h'],
    ['y', 'h', 'x', 'w'],
  ] as const) {
    const s = [...nodes].sort((a, b) => a[x] - b[x])
    const pairs = neighbours(s)
    const gaps = pairs.map(([m, n]) => n[x] - m[x] - m[w])
    if (gaps.every((g) => g >= 0) && pairs.every(([m, n]) => n[y] < m[y] + m[h] && m[y] < n[y] + n[h])) return { axis: x, nodes: s, gaps }
  }
  return null
}

export function setGap(editor: Editor, { axis, nodes }: Row, gap: number) {
  const w = axis === 'x' ? 'w' : 'h'
  let at = nodes[0]?.[axis] ?? 0
  editor.batch(() => {
    for (const n of nodes) {
      if (n[axis] !== at) editor.apply({ type: 'setFrame', id: n.id, x: n.x, y: n.y, w: n.w, h: n.h, [axis]: at })
      at += n[w] + gap
    }
  })
}
