import { registerCustomAction } from '@antithesishq/bombadil/browser'
import type { Editor } from '../src/editor'
import type { Node } from '../src/types'
import { all, differ, doc, editorOf, fields, flat, judge, keep, laidOut, layers, modal, page, press, resting, status, type, typing, until } from './page.ts'

const probe = (name: string, run: (e: Editor, at: number) => unknown) => {
  const action = registerCustomAction(name, async (_document: Document, _window: Window, at: number) => {
    const e = editorOf()
    if (e) await run(e, at)
  })
  return (count: number) => Array.from({ length: count }, (_, at) => action(at))
}

const pick = <T>(items: T[], at: number) => items[at % items.length]
const free = (e: Editor) => resting(e) && !modal() && !typing()
const settle = async () => {
  const on = document.activeElement
  if (on instanceof HTMLElement && typing()) on.blur()
  await until(() => false, 2)
}
const loose = (e: Editor) => e.movable().length === e.selection.length && e.selected().every((n) => ![n.cell, n.anchored, n.overrideOf, e.nodes.get(n.id)?.parent].some(Boolean))
const history = (shift: boolean) => press('z', { code: 'KeyZ', ctrl: true, shift, on: document.body })

export const undo = probe('undo', (e, at) => {
  const can = () => e.snapshot.canUndo
  if (!free(e) || !can()) return
  const was = doc(e)
  let steps = 0
  for (; steps <= at && can(); steps++) {
    const then = doc(e)
    history(false)
    judge('empty', doc(e) === then ? 'undo changed nothing' : null)
  }
  for (; steps && doc(e) !== was; steps--) history(true)
  judge('undo', differ(was, doc(e)))
})

export const step = probe('step', (e) => {
  const gesture = page.gesture
  if (!gesture || !free(e) || doc(e) !== gesture.after) return
  page.gesture = null
  history(false)
  judge('step', differ(gesture.before, doc(e)))
  history(true)
})

export const interrupt = probe('interrupt', () => {
  page.cancels = true
})

export const blurred = probe('blurred', async (e) => {
  const canvas = document.querySelector<HTMLElement>('.canvas')
  if (!canvas || !free(e)) return
  canvas.focus()
  canvas.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', code: 'Space', bubbles: true, cancelable: true }))
  if (!document.querySelector('[data-space]')) return
  window.dispatchEvent(new Event('blur'))
  judge('held', document.querySelector('[data-space]') ? 'the canvas still pans after the window lost the focus with Space down' : null)
  canvas.dispatchEvent(new KeyboardEvent('keyup', { key: ' ', code: 'Space', bubbles: true }))
})

export const leave = probe('leave', async (e, at) => {
  const field = pick(fields(), at)
  if (!field || !resting(e)) return
  await settle()
  const was = doc(e)
  field.focus()
  field.blur()
  await until(() => false, 2)
  judge('leave', differ(was, doc(e)))
})

export const escape = probe('escape', async (e, at) => {
  const field = pick(fields(), at) as HTMLInputElement | undefined
  if (!field || !resting(e) || field.closest('.palette')) return
  await settle()
  if (!document.contains(field) || field.ariaInvalid === 'true') return
  const was = doc(e)
  const value = field.value
  field.focus()
  type(field, `${value}7`)
  press('Escape', { on: field })
  await until(() => false, 2)
  judge('escape', differ(was, doc(e)))
  if (field.isConnected && field.inputMode === 'decimal') judge('escape', field.value === value ? null : `${field.ariaLabel} shows ${field.value}, not ${value}`)
})

export const takes = probe('takes', async (e) => {
  await settle()
  const field = fields().find((f) => f.ariaLabel?.startsWith('X in ')) as HTMLInputElement | undefined
  if (!field || !resting(e) || e.selection.length !== 1 || !loose(e)) return
  const was = doc(e)
  field.focus()
  type(field, `${parseFloat(field.value) + 3}`)
  press('Enter', { on: field })
  await until(() => doc(e) !== was, 10)
  judge('takes', doc(e) === was ? 'a new X did not move the layer' : null)
})

const KEYS: [string, Parameters<typeof press>[1]][] = [
  ['Delete', {}],
  ['Backspace', {}],
  ['ArrowRight', {}],
  ['d', { code: 'KeyD', ctrl: true }],
  ['g', { code: 'KeyG', ctrl: true }],
  ['z', { code: 'KeyZ', ctrl: true }],
  ['H', { code: 'KeyH', shift: true }],
  ['v', { code: 'KeyV', ctrl: true }],
]

const paste = (data: (to: DataTransfer) => void, on: Element = document.activeElement ?? document.body) => {
  const clipboardData = new DataTransfer()
  data(clipboardData)
  on.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }))
}

export const behind = probe('behind', async (e, at) => {
  const dialog = modal()
  if (!dialog || e.version || e.snapshot.pages.some((p) => p.pending)) return
  const was = doc(e)
  const { project, menu } = e
  const [key, init] = pick(KEYS, at)!
  press(key, { ...init, on: dialog })
  paste((to) => to.setData('text/plain', 'behind'), dialog)
  dialog.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2 }))
  await until(() => false, 2)
  judge('modal', e.menu !== menu && e.menu ? 'a right click on a dialog opened the layer menu' : null)
  if (e.project === project) judge('modal', differ(was, doc(e)))
})

export const closes = probe('closes', async (e) => {
  const open = layers()
  if (!open.length || (e.home && !e.project)) return
  const top = modal()
  if (top && !top.matches('.palette:not(.history)')) judge('closes', all('button', top).some((b) => /^(Close|Cancel)$/.test(b.ariaLabel ?? b.textContent)) ? null : `${top.ariaLabel} has no button to close it`)
  for (let i = open.length; i >= 0 && layers().length; i--) {
    const on = modal() ?? document.activeElement ?? document.body
    press('Escape', { on })
    if (on instanceof HTMLDialogElement && on.open) on.requestClose()
    await until(() => false, 2)
  }
  judge('closes', layers()[0]?.outerHTML.slice(0, 200) ?? null)
})

export const preview = probe('preview', async (e, at) => {
  if (e.home || !e.project || !laidOut(e) || modal() || e.version || e.dragging || typing() === !e.editing) return
  press('z', { code: 'KeyZ', ctrl: true, alt: true })
  if (!(await until(() => document.querySelector('.history'), 60))) return judge('preview', 'the version history did not open')
  judge('preview', e.editing ? 'the text is still edited behind the version history' : null)
  const state = () => JSON.stringify([e.pageId, e.back, e.selection])
  const was = doc(e)
  const view = state()
  const options = all('.history [role=option]')
  if (options.length > 1) {
    options[1 + (at % (options.length - 1))]!.focus()
    judge('preview', (await until(() => e.version, 60)) ? null : 'no preview')
  }
  all('.history [aria-label=Close]')[0]!.click()
  if (!(await until(() => !e.version && !modal(), 60))) return judge('preview', 'the preview stays')
  judge('preview', state() === view ? null : `${view} became ${state()}`)
  if (await until(() => laidOut(e), 60)) judge('preview', differ(was, doc(e)))
})

export const menu = probe('menu', async (e, at) => {
  if (!free(e) || layers().length) return
  const at0 = pick(all('.app *, body > * *'), at * 37)
  if (!at0) return
  const inside = !!at0.closest('.stage, .layers')
  const r = at0.getBoundingClientRect()
  at0.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2 }))
  const opened = await until(() => e.menu, 5)
  judge('menu', opened && !inside ? `a right click on ${at0.outerHTML.slice(0, 120)} opened the layer menu` : null)
  if (at0.matches('.canvas')) judge('menu', opened ? null : 'a right click on the canvas opened no menu')
  if (opened) press('Escape')
})

const box = (n: Node) => JSON.stringify([n.x, n.y, n.w, n.h, n.rotation])

export const locked = probe('locked', async (e, at) => {
  const nodes = e.selected()
  if (!free(e) || layers().length || !nodes.length || e.overview || e.vector || e.cropping || !loose(e)) return
  document.querySelector<HTMLElement>('.canvas')!.focus()
  const moved = () => nodes.some((n) => e.nodes.get(n.id) && box(e.nodes.get(n.id)!.node) !== box(n))
  const act = () => (at % 2 ? press('H', { code: 'KeyH', shift: true }) : press('ArrowRight', { shift: at % 4 > 1 }))
  e.batch(() => nodes.forEach((n) => e.apply({ type: 'set', id: n.id, locked: true })))
  act()
  judge('locked', moved() ? 'a locked layer moved' : null)
  history(false)
  if (at % 2) return
  act()
  judge('locked', moved() ? null : 'an arrow key did not move the layer')
})

const WORDS = 'align flip text style table row column page master layer font size swatch mask flat group frame auto order bring send union rotate cell grid insert bold paste dup del hide lock fill d e i'.split(' ')
const LEAVES = /^(Open|Save|Save as|Place image|Make a copy|New document|Copy|Cut|Paste)$/
const LAYERED = /^(Align|Distribute|Flip|Bring|Send|Hide|Lock|Rotate|Bold|Italic|Underline|Strike|Justify|Increase|Decrease|Auto|Duplicate$)/

function beyond(e: Editor, was: Map<string, string>, chosen: Set<string>) {
  const shallow = new Map(flat(e.page.children).map((n) => [n.id, self(n)]))
  return [...was].find(([id, n]) => !chosen.has(id) && shallow.get(id) !== n)?.[1]
}
const story = (n: Node) => (n.kind === 'text' ? n.story : null)
const self = (n: Node) => JSON.stringify({ ...n, children: null, bounds: null, x: null, y: null, w: null, h: null, overset: null })

export const command = probe('command', async (e, at) => {
  if (!free(e)) return
  const was = doc(e)
  const told = e.status
  const here = flat(e.page.children)
  const nodes = new Map(here.map((n) => [n.id, self(n)]))
  const selected = flat(e.selected())
  const stories = new Set(selected.flatMap((n) => story(n) ?? []))
  const chosen = new Set([...selected, ...here.filter((n) => stories.has(story(n) ?? ''))].map((n) => n.id))
  for (const id of e.selection) for (let n = e.nodes.get(id)?.parent; n; n = e.nodes.get(n.id)?.parent) chosen.add(n.id)
  press('k', { code: 'KeyK', ctrl: true, on: document.body })
  if (!(await until(() => document.querySelector('.pal-in'), 60))) return judge('commands', 'the palette did not open')
  type(document.querySelector<HTMLInputElement>('input.pal-in')!, pick(WORDS, at)!)
  await until(() => document.querySelector('.pal-it b'), 30)
  const options = all('.pal-it') as HTMLButtonElement[]
  const chord = (o: HTMLElement) => /^((?:Ctrl|Alt|Shift)\+)+([A-Z])$/.exec([...o.querySelectorAll('kbd')].map((k) => k.textContent).join())
  const round = Math.floor(at / WORDS.length)
  const off = round % 2 ? undefined : options.filter((o) => o.disabled).flatMap((o) => chord(o)?.[0] ?? [])
  const option = pick(
    options.filter((o) => !o.disabled && !LEAVES.test(o.querySelector('.pal-t')!.textContent)),
    round >> 1,
  )
  if (off?.length || !option) {
    press('Escape')
    await until(() => !modal(), 10)
    for (const keys of off ?? []) {
      press(keys.at(-1)!.toLowerCase(), { code: `Key${keys.at(-1)}`, ctrl: keys.includes('Ctrl+'), shift: keys.includes('Shift+'), alt: keys.includes('Alt+'), on: document.body })
      judge('disabled', differ(was, doc(e)) ?? (e.statusError && e.status !== told ? `${keys}: ${status(e)}` : null))
    }
    return
  }
  const title = option.querySelector('.pal-t')!.textContent
  option.click()
  judge('commands', (await until(() => !document.querySelector('.pal-list'), 60)) ? null : `the palette stays after ${title}`)
  judge('commands', e.statusError && e.status !== told && status(e).startsWith('Could not') ? `${title}: ${status(e)}` : null)
  if (LAYERED.test(title) && chosen.size && doc(e) !== was) {
    const other = beyond(e, nodes, chosen)
    judge('scope', other ? `${title} changed ${other.slice(0, 120)}` : null)
  }
})

export const reopen = probe('reopen', async (e, at) => {
  const button = all('button[aria-label=Projects]')[0]
  if (!free(e) || !e.project || !button) return
  const was = doc(e)
  const id = e.project
  page.gesture = null
  button.click()
  const cards = () => all('.home-grid[aria-label=Recent] .home-card button:not([aria-label])')
  if (!(await until(() => cards().length, 300))) return judge('reopen', 'the projects did not open')
  pick(cards(), at % 2 ? 0 : at / 2)!.click()
  judge('reopen', (await until(() => !e.home && e.project && laidOut(e), 600)) ? null : `a project did not open: ${status(e)}`)
  if (e.project === id) judge('reopen', differ(was, doc(e)))
})

export const quickExport = probe('quickExport', () => press('e', { code: 'KeyE', ctrl: true, shift: true, on: document.body }))

export const reload = probe('reload', async (e) => {
  if (!free(e) || !e.project) return
  await settle()
  window.dispatchEvent(new PageTransitionEvent('pagehide'))
  await until(() => false, 30)
  if (!free(e)) return
  keep(e)
  location.reload()
})

export const pasteText = probe('pasteText', (_, at) => {
  if (!modal()) paste((to) => to.setData('text/plain', pick(['Ärger über Öl', 'a\u0308o\u0308u\u0308 e\u0301', '٣ مرحبا', '👩‍👩‍👧 Familie', '\u200b', 'x'.repeat(400), '- eins\n- zwei\n\n1. drei'], at)!))
})

export const pasteImage = probe('pasteImage', async (e, at) => {
  if (modal()) return
  const waiting = e.placing.length
  const canvas = new OffscreenCanvas(8 + at * 60, 40)
  canvas.getContext('2d')!.fillRect(2, 2, 20, 20)
  const file = new File([await canvas.convertToBlob()], `bild-${at}.png`, { type: 'image/png' })
  paste((to) => to.items.add(file))
  await until(() => e.placing.length > waiting, 60)
})

export const wheel = probe('wheel', (e, at) => {
  const canvas = document.querySelector('.canvas')
  if (!canvas || e.home || modal()) return
  const { x, y, width, height } = canvas.getBoundingClientRect()
  canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, clientX: x + width / 2, clientY: y + height / 3, deltaY: at % 2 ? 120 : -120, ctrlKey: at % 4 > 1, shiftKey: at > 3 }))
})

const VALUES = ['12', '-3.5', '150%', '1+2*3', '20mm', '#3366cc', 'cmyk(10 20 30 40)', 'Ä b', '0', '']

export const fill = probe('fill', (_, at) => {
  const inputs = fields()
  const field = pick(inputs, at) as HTMLInputElement | undefined
  if (!field) return
  field.focus()
  type(field, VALUES[Math.floor(at / 30)]!)
  press('Enter', { on: field })
})

export const drop = probe('drop', async (_, at) => {
  const items = all('[draggable=true]')
  const from = pick(items, at)
  const to = pick(items, at * 7 + 1)
  if (!from || !to || from === to) return
  const dataTransfer = new DataTransfer()
  const { x, y, width, height } = to.getBoundingClientRect()
  const at0 = { clientX: x + width * (0.2 + 0.3 * (at % 3)), clientY: y + height * (0.2 + 0.3 * (at % 3)) }
  const send = (on: Element, name: string) => on.dispatchEvent(new DragEvent(name, { bubbles: true, cancelable: true, dataTransfer, ...at0 }))
  send(from, 'dragstart')
  await until(() => false, 2)
  send(to, 'dragover')
  await until(() => false, 2)
  send(to, 'drop')
  send(from, 'dragend')
})
