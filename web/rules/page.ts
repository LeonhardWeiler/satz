import type { Editor } from '../src/editor'
import type { Node } from '../src/types'

export const RULES = [
  'numbers',
  'names',
  'stops',
  'focus',
  'held',
  'modes',
  'panels',
  'urls',
  'growth',
  'undo',
  'empty',
  'step',
  'leave',
  'escape',
  'takes',
  'modal',
  'closes',
  'preview',
  'menu',
  'locked',
  'disabled',
  'commands',
  'scope',
  'reopen',
  'reload',
] as const
export type Rule = (typeof RULES)[number]

type Verdict = { rule: Rule; fault: string | null }
type Fiber = { child: Fiber | null; memoizedProps: { editor?: Editor } | null }

const TEXT = 'input:not([type=checkbox], [type=radio], [type=range], [type=file], [type=color]), textarea'

let verdicts: Verdict[] = []
let before: { project: string | null; was: string } | null = null
let tabbed = false
let installed = false
let touched = false
let cancelled = false
let listening = 0
export const page = { down: false, pressed: '', cancels: false, gesture: null as { before: string; after: string } | null, urls: new Set<string>() }

export function editorOf(): Editor | undefined {
  const root = document.querySelector('#root')
  const key = root && Object.keys(root).find((k) => k.startsWith('__reactContainer'))
  let fiber = key ? (root as unknown as Record<string, Fiber | null>)[key] : null
  while (fiber && !fiber.memoizedProps?.editor) fiber = fiber.child
  return fiber?.memoizedProps?.editor
}

export const judge = (rule: Rule, fault: string | null) => void verdicts.push({ rule, fault })

export const doc = (e: Editor) => JSON.stringify({ ...e.snapshot, images: null, canUndo: null, canRedo: null })

const sorted = (_: string, v: unknown) => (v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : 1))) : v)

function unnamed(text: string) {
  const ids = new Map<string, string>()
  const name = (id: string) => ids.get(id) ?? ids.set(id, `#${ids.size}`).get(id)!
  const { pages, masters, stories, ...rest } = JSON.parse(text) as Record<string, unknown>
  const seen = JSON.stringify([pages, masters, rest])
    .replace(/\d+@\d+/g, name)
    .replace(/-?\d+\.\d+(e-\d+)?/g, (n) => String(+(+n).toFixed(6)))
  return seen + JSON.stringify(JSON.parse(JSON.stringify(stories).replace(/\d+@\d+/g, name)), sorted)
}

export function differ(was: string, is: string) {
  if (was === is) return null
  was = unnamed(was)
  is = unnamed(is)
  if (was === is) return null
  let i = 0
  while (was[i] === is[i]) i++
  return `${was.slice(Math.max(0, i - 200), i + 60)} became ${is.slice(Math.max(0, i - 20), i + 60)}`
}

export const status = (e: Editor) => (typeof e.status === 'string' ? e.status : 'no message')
export const all = (selector: string, from: ParentNode = document) => [...from.querySelectorAll<HTMLElement>(selector)].filter((el) => el.checkVisibility({ visibilityProperty: true }) && !el.closest('[inert]'))
export const modal = () => [...document.querySelectorAll<HTMLDialogElement>('dialog:modal')].at(-1)
export const layers = () => all('dialog[open], .popover')
export const fields = () => all(TEXT, modal() ?? document).filter((el) => !el.matches(':disabled, :read-only, .text-input'))
export const typing = () => !!document.activeElement?.matches(TEXT)
export const laidOut = (e: Editor) => !e.engine.wantedPatterns().length && !e.snapshot.pages.some((p) => p.pending)
export const resting = (e: Editor) => laidOut(e) && e.groups === 0 && !e.editing && !e.pen && !e.version && !e.dragging && !e.home
export const flat = (nodes: Node[]): Node[] => nodes.flatMap((n) => [n, ...('children' in n ? flat(n.children) : [])])

const KEPT = 'satz-rules-kept'
export const keep = (e: Editor) => sessionStorage.setItem(KEPT, JSON.stringify({ project: e.project, was: doc(e) }))

function kept(e: Editor) {
  const text = sessionStorage.getItem(KEPT)
  if (!text || ((!e.project || !laidOut(e)) && performance.now() < 15_000)) return
  sessionStorage.removeItem(KEPT)
  const { project, was } = JSON.parse(text) as { project: string; was: string }
  if (!touched && e.project === project && laidOut(e)) judge('reload', differ(was, doc(e)))
  if (!e.project && (e.statusError || !touched)) judge('reload', `the project did not open after a reload: ${status(e)}`)
}

const frame = () => new Promise((done) => requestAnimationFrame(done))

export async function until(holds: () => unknown, frames = 300) {
  for (let i = 0; i < frames; i++) {
    if (holds()) return true
    await frame()
  }
  return false
}

export function press(key: string, { code = key, ctrl = false, shift = false, alt = false, on = document.activeElement ?? document.body } = {}) {
  const init = { key, code, ctrlKey: ctrl, shiftKey: shift, altKey: alt, bubbles: true, cancelable: true, composed: true }
  on.dispatchEvent(new KeyboardEvent('keydown', init))
  on.dispatchEvent(new KeyboardEvent('keyup', init))
}

export function type(el: HTMLElement, text: string) {
  Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value')!.set!.call(el, text)
  el.dispatchEvent(new InputEvent('input', { bubbles: true, data: text }))
}

function install() {
  installed = true
  const create = URL.createObjectURL.bind(URL)
  const revoke = URL.revokeObjectURL.bind(URL)
  URL.createObjectURL = (o) => {
    const url = create(o)
    page.urls.add(url)
    return url
  }
  URL.revokeObjectURL = (url) => {
    page.urls.delete(url)
    revoke(url)
  }
  for (const to of [window, document]) {
    const add = to.addEventListener.bind(to)
    const remove = to.removeEventListener.bind(to)
    const on = new Set<unknown>()
    const drop = (f: unknown) => {
      if (on.delete(f)) listening--
    }
    to.addEventListener = (type: string, f: EventListener, options?: AddEventListenerOptions | boolean) => {
      const { once, signal } = typeof options === 'object' ? options : {}
      if (!once && !on.has(f)) {
        on.add(f)
        listening++
        signal?.addEventListener('abort', () => drop(f))
      }
      add(type, f, options)
    }
    to.removeEventListener = (type: string, f: EventListener, options?: EventListenerOptions | boolean) => {
      drop(f)
      remove(type, f, options)
    }
  }
  addEventListener(
    'pointerdown',
    (e) => {
      page.down = true
      page.pressed = where(e.target as Element) ?? ''
      cancelled = false
      page.gesture = null
      const editor = editorOf()
      before = editor && resting(editor) && !typing() && !modal() ? { project: editor.project, was: doc(editor) } : null
    },
    true,
  )
  for (const t of ['pointermove', 'pointerup']) addEventListener(t, (e) => cancelled && e.isTrusted && e.stopImmediatePropagation(), true)
  addEventListener(
    'pointermove',
    (e) => {
      if (!page.cancels || !e.isTrusted || !e.buttons || !(e.target instanceof Element)) return
      page.cancels = false
      page.down = false
      cancelled = true
      e.stopImmediatePropagation()
      e.target.dispatchEvent(new PointerEvent('pointercancel', { pointerId: e.pointerId, bubbles: true }))
      if (e.target.hasPointerCapture(e.pointerId)) e.target.releasePointerCapture(e.pointerId)
    },
    true,
  )
  for (const t of ['pointerdown', 'keydown', 'paste', 'drop']) addEventListener(t, () => (touched = true), true)
  for (const t of ['pointerup', 'pointercancel']) addEventListener(t, () => (page.down = false), true)
  addEventListener('keydown', (e) => (tabbed = e.isTrusted && e.key === 'Tab'), true)
}

const NAMED = 'button, input:not([type=file]), select, textarea, a[href], [role=button], [role=option], [role=tab], [role=menuitem], [role=menuitemradio], [role=radio], [role=slider], [role=dialog], [role=listbox], [role=tree], dialog'

function named(el: HTMLElement) {
  const by = el.getAttribute('aria-labelledby')
  return [
    el.ariaLabel,
    el.title,
    by?.split(' ').map((id) => document.getElementById(id)?.textContent),
    'labels' in el && [...((el.labels as NodeList | null) ?? [])].map((l) => l.textContent),
    !el.matches('input, select, textarea, [role=dialog], [role=listbox], [role=tree], dialog') && el.textContent,
  ]
    .flat()
    .some((s) => s && s.trim())
}

const ROVING = '[role=tablist], [role=radiogroup], [role=listbox]:not([aria-activedescendant]), [role=tree]'
const STOPS = '[role=tab], [role=radio], [role=option], [role=treeitem] .layer-name, [role=treeitem] input'

const where = (el: Element | undefined) => (el ? el.outerHTML.slice(0, 160) : null)

const ringed = (el: Element | null, up = 3): boolean => {
  if (!el || up < 0) return false
  const s = getComputedStyle(el)
  return (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0) || s.boxShadow !== 'none' || ringed(el.parentElement, up - 1)
}

function invariants(e: Editor) {
  const numbers = all('input[inputmode=decimal]') as HTMLInputElement[]
  if (numbers.length) judge('numbers', where(numbers.find((i) => i !== document.activeElement && /NaN|Infinity|undefined|null|object/.test(i.value))))
  const geometry = flat(e.page.children)
  if (geometry.length) judge('numbers', geometry.find((n) => [n.x, n.y, n.w, n.h, n.rotation, n.opacity].some((v) => !Number.isFinite(v)))?.name ?? null)

  judge('names', where(all(NAMED).find((el) => !named(el))))
  for (const box of all(ROVING)) {
    const stops = all(STOPS, box).filter((el) => !el.matches(':disabled'))
    if (stops.length) judge('stops', [box, ...stops].filter((el) => el.tabIndex >= 0).length === 1 || box.ariaLabel === 'Results' ? null : where(box))
  }

  const el = document.activeElement
  if (tabbed && el instanceof HTMLElement && el !== document.body && !el.matches('dialog, .canvas, .text-input')) {
    const r = el.getBoundingClientRect()
    judge('focus', ringed(el) && r.width > 0 && r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth ? null : where(el))
  }

  const of = <T>(rule: Rule, held: T | null, holds: (held: T) => unknown) => held !== null && judge(rule, holds(held) ? null : JSON.stringify(held))
  const kind = (id: string) => e.nodes.get(id)?.node.kind
  of('modes', e.editing, (m) => kind(m.id) === 'text')
  of('modes', e.vector, (m) => kind(m.id) === 'shape')
  of('modes', e.cropping, (id) => e.nodes.has(id))
  of('modes', e.renaming, (id) => e.nodes.has(id))
  const gone = e.selection.find((id) => !e.nodes.has(id))
  if (e.selection.length) judge('modes', gone === undefined ? null : `the selected layer ${gone} ${e.lookup(gone) ? 'is on another page' : 'is gone'}`)

  const rows = [...document.querySelectorAll<HTMLElement>('.layers:not([inert]) [role=treeitem][data-id]')]
  if (rows.length && e.selection.length) judge('panels', where(rows.find((r) => (r.ariaSelected === 'true') !== e.selection.includes(r.dataset.id!))))
  const pressed = [...document.querySelectorAll('.switcher [aria-pressed=true]')]
  const index = e.snapshot.pages.findIndex((p) => p.id === e.pageId)
  if (pressed.length) judge('panels', pressed.some((b) => b.textContent === e.snapshot.labels[index]) ? null : `the switcher shows ${pressed.map((b) => b.textContent).join()} on page ${index + 1}`)
  judge('panels', document.title === `${e.dirty ? '* ' : ''}${e.file.name} - Satz` ? null : document.title)

  judge('urls', page.urls.size <= e.placing.length ? null : `${page.urls.size} object URLs for ${e.placing.length} images to place`)
  judge('growth', listening > 60 ? `${listening} listeners were added to the window and stay` : document.body.childElementCount > 20 ? `${document.body.childElementCount} elements hang on the body` : null)
}

export function look() {
  if (!installed) install()
  const e = editorOf()
  if (before !== null && !page.down) {
    if (e && e.project === before.project && !e.snapshot.canRedo && doc(e) !== before.was) page.gesture = { before: before.was, after: doc(e) }
    before = null
  }
  if (e) {
    kept(e)
    invariants(e)
  }
  tabbed = false
  const met: Record<string, number> = {}
  const faults: Record<string, string> = {}
  for (const { rule, fault } of verdicts) {
    met[rule] = (met[rule] ?? 0) + 1
    if (fault !== null) faults[rule] ??= fault
  }
  verdicts = []
  const open = [e?.dragging && 'a drag', e && e.groups > 0 && !e.pen && !e.editing && 'an undo group', document.documentElement.matches('.scrubbing') && 'a scrub', document.querySelector('[data-space], [data-panning]') && 'panning'].filter(Boolean)
  return {
    at: performance.now(),
    met,
    faults,
    notice: document.querySelector('main.notice')?.textContent ?? null,
    blank: !document.querySelector('#root')?.childElementCount,
    busy: !!e && (e.exporting || !!document.querySelector('[data-decoding]') || e.snapshot.pages.some((p) => p.pending)),
    held: open.length && !page.down ? `${open.join(', ')} after a press on ${page.pressed}` : null,
  }
}
