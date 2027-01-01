import type { Editor } from './editor'
import type { Span, TextNode, TextProps, Typeface } from './model'
import { tab } from './cells'
import type { Restyle, Run, TextAlign, TextDecoration } from './types'

export const PAGE_NUMBER = '\u0018'
export const DATE = '\u0019'

export type Editing = { id: string; anchor: number; focus: number }

export function carried(before: string, after: string, { anchor, focus }: Pick<Editing, 'anchor' | 'focus'>) {
  const shorter = Math.min(before.length, after.length)
  let head = 0
  while (head < shorter && before[head] === after[head]) head++
  let tail = 0
  while (tail < shorter - head && before.at(-1 - tail) === after.at(-1 - tail)) tail++
  const move = (at: number) => (at <= head ? at : at >= before.length - tail ? at + after.length - before.length : Math.min(at, after.length - tail))
  return { anchor: move(anchor), focus: move(focus) }
}

const words = new Intl.Segmenter(undefined, { granularity: 'word' })
const graphemes = new Intl.Segmenter()
export const MAC = /Mac|iP/.test(navigator.platform)

function textOf(editor: Editor) {
  const n = editor.editing && editor.nodes.get(editor.editing.id)?.node
  return n?.kind === 'text' ? editor.storyOf(n).text : ''
}

export function range(e: Editing): [number, number] {
  return [Math.min(e.anchor, e.focus), Math.max(e.anchor, e.focus)]
}

function before(text: string, i: number, word: boolean) {
  if (word) {
    let at = 0
    for (const s of words.segment(text)) if (s.isWordLike && s.index < i) at = s.index
    return at
  }
  return i > 0 ? graphemes.segment(text).containing(i - 1)!.index : 0
}

function after(text: string, i: number, word: boolean) {
  if (word) {
    for (const s of words.segment(text)) if (s.isWordLike && s.index + s.segment.length > i) return s.index + s.segment.length
    return text.length
  }
  const s = graphemes.segment(text).containing(i)
  return s ? s.index + s.segment.length : text.length
}

export function wordAt(text: string, i: number): [number, number] {
  for (const s of words.segment(text)) if (s.index <= i && i < s.index + s.segment.length) return [s.index, s.index + s.segment.length]
  return [i, i]
}

export function insert(editor: Editor, text: string | Run[]) {
  const e = editor.editing
  if (!e) return
  const [a, b] = range(e)
  if (!text.length && a === b) return
  editor.beginTyping()
  const node = editor.nodes.get(e.id)!.node as TextNode
  const length = () => editor.storyOf(node).text.length
  const before = length()
  editor.apply(typeof text === 'string' ? { type: 'editText', id: e.id, range: [a, b], text } : { type: 'pasteText', id: e.id, range: [a, b], runs: text })
  const at = b + length() - before
  editor.set({ editing: { id: e.id, anchor: at, focus: at } })
}

export function select(editor: Editor, anchor: number, focus: number) {
  const e = editor.editing
  if (!e) return
  editor.endTyping()
  editor.set({ editing: { id: e.id, anchor, focus } })
}

const LOREM = 'lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua ut enim ad minim veniam quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat'.split(
  ' ',
)

export function lorem(before: string) {
  const m = /\blorem(\d+)?$/i.exec(before)
  if (!m) return null
  const n = Math.min(Math.max(Number(m[1] ?? 10), 1), 10000)
  const words = Array.from({ length: n }, (_, i) => LOREM[i % LOREM.length]).join(' ')
  return { length: m[0].length, text: `L${words.slice(1)}.` }
}

function move(editor: Editor, to: number, extend: boolean) {
  const e = editor.editing!
  select(editor, extend ? e.anchor : to, to)
}

export function within(spans: Span[], r: [number, number]) {
  let at = 0
  return spans.filter((s) => (at += s.len) > r[0] && at - s.len < r[1])
}

const FACE = { b: /bold|black|heavy/i, i: /italic|oblique/i }

function face(fonts: Typeface[], f: Typeface, key: 'b' | 'i', on: boolean) {
  if (FACE[key].test(f.style) === on) return [f] as const
  const bold = key === 'b' ? on : FACE.b.test(f.style)
  const italic = key === 'i' ? on : FACE.i.test(f.style)
  const style = [bold && 'Bold', italic && 'Italic'].filter(Boolean).join(' ') || 'Regular'
  return [fonts.find((o) => o.family === f.family && o.style.toLowerCase() === style.toLowerCase()), `${f.family} ${style}`] as const
}

export type Format = { textAlign: TextAlign } | { textDecoration: TextDecoration } | { face: 'b' | 'i' } | { size: number }

export function format(editor: Editor, f: Format) {
  const ed = editor.editing
  const nodes = (ed ? [editor.nodes.get(ed.id)!.node] : editor.selected()).filter((n): n is TextNode => n.kind === 'text')
  const r = ed && ed.anchor !== ed.focus ? range(ed) : null
  const all = nodes.map((n) => editor.storyOf(n).spans)
  if (!(r ? within(all[0] ?? [], r) : all.flat()).length) return
  const set = (props: TextProps) => nodes.forEach((n) => editor.apply({ type: 'format', id: n.id, range: r, ...props }))
  const restyle = (change: Restyle) => editor.apply({ type: 'restyle', ids: nodes.map((n) => n.id), range: r, change })
  editor.endTyping()
  editor.batch(() => {
    if ('textAlign' in f) set(f)
    else if ('textDecoration' in f) restyle({ kind: 'decoration', to: f.textDecoration })
    else if ('face' in f) {
      const { fonts } = editor.snapshot
      const texts = nodes.map((n, i) => {
        let at = 0
        const runs = all[i]!.map((s) => ({ range: [Math.max(at, r?.[0] ?? 0), Math.min((at += s.len), r?.[1] ?? at)] as [number, number], font: s.font ?? fonts[0]! }))
        return { id: n.id, runs: r ? runs.filter(({ range: [a, b] }) => a < b) : runs }
      })
      const used = texts.flatMap((t) => t.runs.map((x) => x.font))
      const has = (x: Typeface) => FACE[f.face].test(x.style)
      const on = !used.some(has) || used.some((x) => !has(x) && face(fonts, x, f.face, true)[0])
      for (const { id, runs } of texts) {
        const to = runs.map((x) => face(fonts, x.font, f.face, on)[0])
        if (to[0] && to.every((x) => x?.hash === to[0]!.hash)) editor.apply({ type: 'format', id, range: r, font: to[0] })
        else runs.forEach(({ range, font }, i) => to[i] && to[i] !== font && editor.apply({ type: 'format', id, range, font: to[i] }))
      }
      const missing = used.map((x) => face(fonts, x, f.face, on)).find(([to]) => !to)
      if (missing) editor.say(`No ${missing[1]} in this document.`)
    } else restyle({ kind: 'size', by: f.size })
  })
}

export function handleTextKey(editor: Editor, e: KeyboardEvent): boolean {
  const ed = editor.editing
  if (!ed) return false
  const text = textOf(editor)
  const mod = e.ctrlKey || e.metaKey
  const key = e.key.toLowerCase()
  const [a, b] = range(ed)
  const { focus } = ed
  const extend = e.shiftKey
  const engine = editor.engine
  const word = MAC ? e.altKey : mod
  if (e.key === 'Escape') editor.stopEditing()
  else if (MAC && e.metaKey && e.key.startsWith('Arrow')) {
    const [start = 0, end = 0] = e.key === 'ArrowUp' || e.key === 'ArrowDown' ? [0, text.length] : engine.textLine(ed.id, focus)
    move(editor, e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? start : end, extend)
  } else if (e.key === 'ArrowLeft') move(editor, a !== b && !extend && !word ? a : before(text, focus, word), extend)
  else if (e.key === 'ArrowRight') move(editor, a !== b && !extend && !word ? b : after(text, focus, word), extend)
  else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
    const up = e.key === 'ArrowUp'
    const [x = 0, top = 0, bottom = 0] = engine.caret(ed.id, focus)
    let to = engine.textIndex(ed.id, x, up ? top - 0.5 : bottom + 0.5)
    if (engine.textLine(ed.id, to)[0] === engine.textLine(ed.id, focus)[0]) {
      const n = editor.nodes.get(ed.id)?.node
      const frame = n?.kind === 'text' ? n : undefined
      const [start = 0, end = 0] = frame ? engine.frameRange(frame.id) : [0, 0]
      if (up) to = frame?.prev ? Math.max(0, start - 1) : 0
      else to = frame?.next && end < text.length ? end : text.length
    }
    move(editor, to, extend)
  } else if (e.key === 'Home' || e.key === 'End') {
    const [start = 0, end = 0] = mod ? [0, text.length] : engine.textLine(ed.id, focus)
    move(editor, e.key === 'Home' ? start : end, extend)
  } else if (e.key === 'Backspace' || e.key === 'Delete') {
    const forward = e.key === 'Delete'
    if (a === b) {
      const to = forward ? after(text, a, word) : before(text, a, word)
      if (to === a) return true
      editor.set({ editing: { ...ed, anchor: a, focus: to } })
    }
    insert(editor, '')
  } else if (e.key === 'Enter') insert(editor, '\n')
  else if (mod && key === 'a') select(editor, 0, text.length)
  else if (e.key === 'Tab') {
    const m = a === b && lorem(text.slice(0, a))
    if (m) {
      select(editor, a - m.length, a)
      insert(editor, m.text)
    } else if (!tab(editor, ed.id, e.shiftKey) && !e.shiftKey) insert(editor, '\t')
  } else return false
  return true
}
