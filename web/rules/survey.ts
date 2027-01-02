import { corners } from '../src/handles'
import { fitView } from '../src/renderer'
import type { Editor } from '../src/editor'
import type { Node } from '../src/types'
import { all, differ, doc, editorOf, flat, judge, layers, look, modal, press, resting, status, typing, until } from './page.ts'

type Spot = { x: number; y: number }
export type Act = { how: 'click' | 'double' | 'right' | 'shift' | 'drag' | 'alt' | 'key' | 'fill' | 'escape' | 'leave' | 'paste' | 'out'; text?: string }
export type Todo = Act & { pair: string; again?: boolean }

const MANY = 12
const CONTROLS = 'button, input:not([type=file]), textarea, select, summary, [role=button], [role=option], [role=treeitem], [role=slider], .scrubs, .panel-resize'
const GLOBAL = ['Tab', 'Shift+Tab', 'Enter', 'Shift+Enter', 'Escape', 'Backspace', 'Space', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Shift+ArrowRight', 'Alt+ArrowUp', 'b', '-', 'x']
const LAYER = ['Tab', 'Enter', 'Escape', 'ArrowDown', 'ArrowUp', 'Home', 'End', 'Delete', 'Control+d', 'Control+g', 'Control+z']
const WHOLE = ['Delete', 'Control+d', 'Control+g', 'Control+z']

let spots = new Map<string, { el: HTMLElement } | { from: () => Spot }>()
let rest: { project: string | null; was: string; inert: boolean } | null = null
let told: unknown
let calm: unknown = true

const plain = (text: string) =>
  [
    ...text
      .replace(/\s+/g, ' ')
      .trim()
      .replace(/[\d.,]*\d/g, '#'),
  ]
    .slice(0, 48)
    .join('')
const nameOf = (el: Element) => plain([el.ariaLabel, el instanceof HTMLInputElement && el.labels?.[0]?.textContent, (el as HTMLElement).title, el.textContent].find((t): t is string => !!t) ?? '')

function kindOf(e: Editor, n: Node) {
  const entry = e.nodes.get(n.id)
  return [briefly(n), entry?.parent && `in ${entry.parent.kind}`].filter(Boolean).join(' ')
}

const briefly = (n: Node) => (n.locked ? 'locked' : [n.kind, n.cell && 'cell', n.anchored && 'anchored', n.overrideOf && 'override'].filter(Boolean).join(' '))

function selection(e: Editor, called: (n: Node) => string) {
  const kinds = new Set(e.selected().map(called))
  return e.selection.length > 1 ? `several ${kinds.size > 1 ? 'kinds' : [...kinds][0]}` : ([...kinds][0] ?? 'nothing')
}

function place(e: Editor) {
  const mode = e.editing
    ? e.editing.anchor === e.editing.focus
      ? 'caret'
      : 'range'
    : e.pen
      ? `pen ${Math.min(e.pen.anchors.length, 2)}`
      : e.vector
        ? `vector ${e.vector.mode} ${Math.min(e.vector.at.length, 2)}`
        : e.cropping
          ? 'cropping'
          : e.threading
            ? 'threading'
            : e.placing.length
              ? 'placing'
              : e.tool
  const screen = e.home ? `home ${!!e.project}` : e.version ? 'version' : e.overview ? `overview ${Math.min(e.overview.length, 2)}` : e.master ? 'master' : 'page'
  const bare = e.home || !!e.overview
  const full = [screen, mode, bare ? '' : selection(e, (n) => kindOf(e, n))].join(' | ')
  const chosen = mode === 'move' || e.editing ? selection(e, briefly) : ''
  return { screen, full, brief: bare ? screen : [screen, mode, chosen].join(' | ') }
}

const titled = (el: HTMLElement) => `${el.tagName === 'DIALOG' ? 'dialog' : 'popover'} ${nameOf(el.ariaLabel ? el : (el.querySelector('h1, h2, [aria-label]') ?? el)).replace(/ in .*/, ' in a mode')}`

export function survey(keys: string[]) {
  const e = editorOf()!
  const { screen, full, brief } = place(e)
  const top = modal() ?? layers().at(-1)
  const layer = top && titled(top)
  const main = layer ?? brief
  const state = [layer, full, e.tab, e.renaming ? 'renaming' : ''].join(' | ')
  const todo: Todo[] = []
  spots = new Map()
  const add = (at: string, name: string, act: Act, spot?: { el: HTMLElement } | { from: () => Spot }) => {
    const pair = `${at} > ${act.how} ${name}${act.text === undefined ? '' : ` ${JSON.stringify(act.text)}`}`
    if (spots.has(pair) || todo.some((t) => t.pair === pair)) return
    if (spot) spots.set(pair, spot)
    todo.push({ ...act, pair })
  }

  for (const el of all(CONTROLS, top ?? document)) {
    if (el.matches(':disabled, [aria-disabled=true], .text-input')) continue
    const near = el.closest('.left') ? `left ${e.tab} | ${screen}` : el.closest('header.bar') ? `bar | ${screen} | ${!!e.selection.length}` : el.closest('.right') ? `right | ${main}` : main
    const list = el.closest('[role=listbox], [role=menu], .glyph-grid')
    const same = list ? [...list.querySelectorAll(el.matches('[role=option]') ? '[role=option]' : 'button')] : []
    const i = same.indexOf(el)
    if (same.length > MANY && !top?.matches('.palette') && i > 1 && i < same.length - 1) continue
    const row = el.closest<HTMLElement>('[role=treeitem][data-id]')
    const node = row && e.nodes.get(row.dataset.id!)?.node
    const name = `${el.role ?? el.tagName.toLowerCase()} ${same.length > MANY && !top?.matches('.palette') ? `${nameOf(list!)} ${i === 0 ? 'first' : i === 1 ? 'second' : 'last'}` : node ? `${briefly(node)} ${el === row ? '' : plain((el.ariaLabel ?? el.className).replace(node.name, ''))}` : nameOf(el)}`
    const spot = { el }
    if (el.matches('.scrubs, .panel-resize, [role=slider], input[type=range]')) add(near, name, { how: 'drag' }, spot)
    if (el.matches('input:not([type=checkbox], [type=radio], [type=range], [type=color]), textarea')) {
      if (el.matches(':read-only')) continue
      for (const text of (el as HTMLInputElement).inputMode === 'decimal' ? ['12', '-3.5', '1e9', ''] : ['Ä b', '']) add(near, name, { how: 'fill', text }, spot)
      add(near, name, { how: 'escape', text: '7' }, spot)
      add(near, name, { how: 'leave' }, spot)
    } else if (!el.matches('.scrubs, .panel-resize')) add(near, name, { how: 'click' }, spot)
    if (el === row) for (const how of ['double', 'right', 'shift', 'drag'] as const) add(near, name, { how }, spot)
  }
  for (const key of layer ? LAYER : GLOBAL) add(main, '', { how: 'key', text: key })
  if (layer) add(main, 'of every layer', { how: 'out' })
  else {
    for (const text of keys) add(main, '', { how: 'key', text })
    for (const text of ['words', 'image']) add(main, '', { how: 'paste', text })
    if (!e.overview && !e.home) onCanvas(e, (name, how, from) => add(main, name, { how }, { from }))
  }
  return { state, todo }
}

function onCanvas(e: Editor, add: (name: string, how: Act['how'], from: () => Spot) => void) {
  const canvas = document.querySelector<HTMLElement>('.canvas')!
  const view = () => {
    const r = canvas.getBoundingClientRect()
    const v = fitView(e.sheets, canvas.clientWidth, canvas.clientHeight)
    return (p: Spot, dx = 0, dy = 0) => ({ x: Math.min(Math.max(r.x + v.x + p.x * v.zoom + dx, r.x + 4), r.right - 4), y: Math.min(Math.max(r.y + v.y + p.y * v.zoom + dy, r.y + 4), r.bottom - 4) })
  }
  const sheet = e.sheets.at(-1)!
  const blank = () => view()({ x: sheet.x + sheet.width, y: sheet.height }, 20, 20)
  for (const how of ['click', 'double', 'right', 'drag'] as const) {
    add('beside the page', how, blank)
    add('the page', how, () => view()({ x: sheet.x + 2, y: sheet.height - 2 }))
  }
  const seen = new Set<string>()
  for (const n of flat(e.page.children)) {
    const name = `${kindOf(e, n)}${e.selection.includes(n.id) ? ' selected' : ''}`
    if (n.hidden || seen.has(name)) continue
    seen.add(name)
    const middle = () => {
      const b = e.shown(n)
      return view()({ x: b.x + b.w / 2, y: b.y + b.h / 2 })
    }
    for (const how of ['click', 'double', 'right', 'shift', 'drag', 'alt'] as const) add(name, how, middle)
  }
  const one = e.selected()[0]
  if (!one || e.selection.length > 1) return
  const at = (i: number) => corners(e.shown(one))[i]!
  for (const [name, from] of [
    ['corner', () => view()(at(2))],
    ['first corner', () => view()(at(0))],
    ['edge', () => view()({ x: (at(1).x + at(2).x) / 2, y: (at(1).y + at(2).y) / 2 })],
    ['outside of a corner', () => view()(at(2), 12, 12)],
    ['inside of a corner', () => view()(at(0), 12, 12)],
  ] as const)
    for (const how of ['drag', 'alt', 'shift', 'click', 'double'] as const) add(name, how, from)
}

const loaded = (e: Editor) => (!e.overview || document.querySelector('.overview')) && (!e.dialog || layers().length > 0)
const quiet = (e: Editor) => !e.exporting && loaded(e) && !document.querySelector('[data-decoding]') && !e.snapshot.pages.some((p) => p.pending)

export async function aim(pair: string) {
  const e = editorOf()!
  rest = resting(e) && !typing() ? { project: e.project, was: doc(e), inert: !!modal() } : null
  told = e.status
  const spot = spots.get(pair)
  if (!spot) return null
  if ('from' in spot) {
    e.viewport?.fit()
    await until(() => false, 1)
    return spot.from()
  }
  const { el } = spot
  el.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  const r = el.getBoundingClientRect()
  const x = r.x + Math.min(r.width / 2, el.matches('[role=treeitem]') ? 60 : Infinity)
  const y = r.y + Math.min(r.height / 2, 14)
  const hit = document.elementFromPoint(x, y)
  return hit && (el.contains(hit) || hit.contains(el) || (el as HTMLInputElement).labels?.[0]?.contains(hit)) ? { x, y } : null
}

export function paste(what: string) {
  const clipboardData = new DataTransfer()
  const send = () => (document.activeElement ?? document.body).dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }))
  if (what === 'words') return (clipboardData.setData('text/plain', 'Ärger\n\n٣ مرحبا 👩‍👩‍👧'), void send())
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 40
  canvas.getContext('2d')!.fillRect(2, 2, 20, 20)
  return new Promise<void>((done) =>
    canvas.toBlob((b) => {
      clipboardData.items.add(new File([b!], 'bild.png', { type: 'image/png' }))
      send()
      done()
    }),
  )
}

export async function out() {
  for (let i = layers().length; i >= 0 && layers().length; i--) {
    const on = modal()
    press('Escape', { on: on ?? document.activeElement ?? document.body })
    if (on instanceof HTMLDialogElement && on.open) on.requestClose()
    await until(() => false, 2)
  }
  const e = editorOf()
  if (!e?.home || e.project) judge('closes', layers()[0]?.outerHTML.slice(0, 200) ?? null)
}

export const ready = () => {
  const e = editorOf()
  return !!e?.project && !e.home && quiet(e) && resting(e)
}

export async function settled() {
  await until(() => false, 2)
  editorOf()?.['endNudge']()
  calm = await until(() => !document.querySelector('#root') || !editorOf() || quiet(editorOf()!), 1200)
}

export async function verdict(act: Act, again: boolean) {
  const e = editorOf()
  if (e && rest && e.project === rest.project) {
    const { was, inert } = rest
    const same = act.how === 'escape' || act.how === 'leave' || (act.how === 'key' && inert && WHOLE.includes(act.text!))
    const is = doc(e)
    if (same) judge(act.how === 'key' ? 'modal' : (act.how as 'escape'), differ(was, is))
    else if (!again && is !== was && resting(e) && !typing() && !modal() && !e.snapshot.canRedo) {
      const history = async (shift: boolean) => {
        press('z', { code: 'KeyZ', ctrl: true, shift, on: document.body })
        await until(() => quiet(e), 300)
      }
      await history(false)
      const clicks = act.how === 'double' && !modal() && differ(was, doc(e)) ? 2 : 1
      if (clicks === 2) await history(false)
      if (!modal()) {
        judge('step', differ(was, doc(e)))
        for (let i = 0; i < clicks; i++) await history(true)
        if (!modal()) judge('undo', differ(is, doc(e)))
      }
    }
    if (act.how !== 'fill' && !e.threading && e.statusError && e.status !== told && status(e).startsWith('Could not')) judge('commands', status(e))
  }
  rest = null
  const { faults, notice, blank, held } = look()
  return { ...faults, ...(notice !== null && { running: notice }), ...(blank && { shown: 'the page is blank' }), ...(held && { held }), ...(!calm && { busy: 'still busy after 20 seconds' }) }
}
