import type { Editor } from './editor'
import { upright } from './handles'
import type { Box } from './renderer'

export type Presence = { page: string; at: [number, number] | null; selection: string[]; caret: [string, number] | null }
export type Other = Presence & { name: string }

const COLORS = 6
const MOST = 50

export const who = (id: number) => `var(--who-${id % COLORS})`
export const initial = (name: string) => [...name][0]!.toUpperCase()

const number = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v)

export function read(name: string, json: string): Other {
  const { page, at, selection, caret } = JSON.parse(json) as Record<string, unknown>
  return {
    name: name.trim().slice(0, 40) || 'Guest',
    page: String(page),
    at: Array.isArray(at) && number(at[0]) && number(at[1]) ? [at[0], at[1]] : null,
    selection: Array.isArray(selection) ? selection.slice(0, MOST).map(String) : [],
    caret: Array.isArray(caret) && number(caret[1]) ? [String(caret[0]), caret[1]] : null,
  }
}

export function own(editor: Editor): Presence {
  const { pointer: p, editing, selection } = editor
  const sheet = p && (editor.sheets.findLast((s) => p.x >= s.x) ?? editor.sheets[0])
  const round = (v: number) => Math.round(v * 10) / 10
  return {
    page: sheet?.id ?? editor.pageId,
    at: p && sheet ? [round(p.x - sheet.x), round(p.y)] : null,
    selection: editing ? [] : selection.slice(0, MOST),
    caret: editing && [editing.id, editing.focus],
  }
}

function element(id: number, className: string, style: Partial<CSSStyleDeclaration>, name?: string) {
  const e = document.createElement('div')
  e.className = className
  Object.assign(e.style, style)
  e.style.setProperty('--who', who(id))
  if (name) e.append(Object.assign(document.createElement('span'), { textContent: name }))
  return e
}

export function drawOthers(layer: HTMLElement, editor: Editor, view: { x: number; y: number; zoom: number }) {
  if (!editor.others.size && !layer.childElementCount) return
  const at = ({ x, y, w, h }: Box) => ({ left: `${view.x + x * view.zoom}px`, top: `${view.y + y * view.zoom}px`, width: `${w * view.zoom}px`, height: `${h * view.zoom}px` })
  const shown = (id: string) => {
    const entry = editor.nodes.get(id)
    return entry?.page && editor.sheets.some((s) => s.id === entry.page!.id) ? entry.node : undefined
  }
  const out = [...editor.others].flatMap(([id, o]) => {
    const frames = o.selection.flatMap((n) => shown(n) ?? []).map((n) => element(id, 'other-frame', at(upright(editor.shown(n)))))
    const text = o.caret && shown(o.caret[0])
    if (o.caret && text?.kind === 'text') {
      const [x = 0, top = 0, bottom = 0] = editor.engine.caret(text.id, Math.min(o.caret[1], editor.storyOf(text).text.length))
      frames.push(element(id, 'other-caret', { ...at({ x: x + editor.dx(text.id), y: top, w: 0, h: bottom - top }), width: '' }, o.name))
    }
    const sheet = o.at && editor.sheets.find((s) => s.id === o.page)
    if (o.at && sheet) frames.push(element(id, 'other-pointer', { left: `${view.x + (sheet.x + o.at[0]) * view.zoom}px`, top: `${view.y + o.at[1] * view.zoom}px` }, o.name))
    return frames
  })
  layer.replaceChildren(...out)
}
