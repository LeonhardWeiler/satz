import { useSyncExternalStore, type ReactNode } from 'react'
import { Engine } from './engine/engine'
import { textSizing, type Command, type Props, type Container, type Modes, type Node, type Page, type Palette, type Resizing, type Scope, type Sheet, type Snapshot, type TextNode, type Typeface, type Version } from './model'
import type { Previewed } from './exportProtocol'
import type { Handle } from './file'
import type { Live } from './live'
import type { Other } from './presence'
import { patterns } from './hyph'
import { penPath, type Anchor } from './pen'
import type { Box } from './renderer'
import { isCell } from './cells'
import { index, type Entry } from './select'
import { contours, toPath, type At, type Contour } from './vector'
import { carried, type Editing } from './textEdit'
import type { Format } from './Preflight'
import { matches, NO_QUERY, type Match, type Query } from './find'

export type Shape = 'rect' | 'line' | 'ellipse' | 'polygon' | 'star'
export type Tool = 'move' | 'frame' | 'text' | 'pen' | 'eyedropper' | 'table' | Shape
export type Pen = { parent: string; dx: number; id?: string; anchors: Anchor[] }
export type Dialog = 'palette' | 'help' | 'settings' | 'history' | 'glyphs' | 'share'
export type Menu = { x: number; y: number; sub?: 'transform' | 'table' | 'zoom' }
export type Viewport = { fit(): void; fitSelection(): void; zoomTo(zoom: number): void; zoomBy(factor: number): void }
export const SHOWN = { left: false, right: false, leftNarrow: true, rightNarrow: true, ui: false, rulers: false }

export { MM } from './types'
import { ANCHOR, PT_PER_IN } from './types'
export const CLIP = 'application/x-satz-layers'
export const RUNS = 'application/x-satz-text'
const plain = (text: string) => text.replaceAll(ANCHOR, '')

export const timed = 'satzPerf' in globalThis ? (name: string, start: number) => void performance.measure(name, { start }) : () => {}

export const UNTITLED: { name: string; handle: Handle | null } = { name: 'Untitled.satz', handle: null }

export const scopeOf = ({ swatches, collections, variables }: Palette, modes: Modes = {}): Scope => ({
  swatches,
  collections,
  variables,
  modes,
})

const verbs: Record<Command['type'], string> = {
  create: 'create the layer',
  placeImage: 'place the image',
  setFrame: 'move or resize the layer',
  setText: 'change the text',
  editText: 'edit the text',
  pasteText: 'paste the text',
  replaceAll: 'replace all',
  format: 'format the text',
  scaleText: 'scale the text',
  restyle: 'change the text',
  addTextStyle: 'add the text style',
  setTextStyle: 'change the text style',
  deleteTextStyle: 'delete the text style',
  toc: 'build the table of contents',
  anchor: 'anchor the layer',
  unanchor: 'release the anchored layer',
  tableInsert: 'insert the row or column',
  tableDelete: 'delete the row or column',
  mergeCells: 'merge the cells',
  splitCell: 'split the cell',
  sizeTable: 'size the table',
  set: 'change the layer',
  setPath: 'change the path',
  fitImage: 'fit the image',
  flip: 'flip the layer',
  flatten: 'flatten the layer',
  boolean: 'combine the shapes',
  align: 'align the layers',
  space: 'space the layers',
  turn: 'rotate',
  rotate: 'rotate',
  fillArea: 'fill the area',
  delete: 'delete the layers',
  group: 'group the layers',
  ungroup: 'ungroup the layers',
  mask: 'mask the layers',
  autoLayout: 'add auto layout',
  move: 'move the layers',
  order: 'reorder the layers',
  duplicate: 'duplicate the layers',
  copy: 'copy the layers',
  setDocument: 'change the document',
  relink: 'relink the image',
  embed: 'embed the images',
  paste: 'paste the copied layers',
  addPage: 'add a page',
  setSection: 'change the section',
  duplicatePage: 'duplicate the page',
  setPage: 'change the page',
  setGrids: 'change the grids',
  setGuides: 'change the guides',
  deletePages: 'delete the pages',
  movePages: 'move the pages',
  addMaster: 'add a master',
  setMaster: 'rename the master',
  deleteMasters: 'delete the masters',
  useMaster: 'apply the master',
  override: 'override the master layer',
  resetToMaster: 'reset to the master',
  thread: 'thread the text frames',
  threadBefore: 'thread the text frames',
  unthread: 'unthread the text frame',
  addSwatch: 'add the swatch',
  setSwatch: 'change the swatch',
  deleteSwatch: 'delete the swatch',
  addCollection: 'add the collection',
  duplicateVariable: 'duplicate the variable',
  setCollection: 'rename the collection',
  deleteCollection: 'delete the collection',
  addMode: 'add the mode',
  setMode: 'rename the mode',
  deleteMode: 'delete the mode',
  addVariable: 'add the variable',
  setVariable: 'change the variable',
  deleteVariable: 'delete the variable',
  bind: 'bind the variable',
  useMode: 'switch the mode',
  restore: 'restore the version',
  undo: 'undo',
  redo: 'redo',
  beginUndoGroup: 'start an undo step',
  endUndoGroup: 'end an undo step',
}

const NODE_FIELDS = [
  ['renaming', undefined],
  ['hover', undefined],
  ['cropping', undefined],
  ['threading', 'text'],
  ['editing', 'text'],
  ['vector', 'shape'],
] as const

const EDITING = new Set(['tool', 'editing', 'vector', 'pen', 'placing', 'threading', 'cropping', 'renaming', 'renamingPage', 'editingSwatch', 'guide'])

export class Editor {
  readonly snapshot: Snapshot

  readonly nodes: Map<string, Entry>
  readonly selection: string[] = []
  readonly tool: Tool = 'move'
  readonly renaming: string | null = null
  readonly hover: string | null = null
  readonly guide: { id: string; axis: 'x' | 'y'; index: number } | null = null
  readonly pen: Pen | null = null
  readonly dragging: boolean = false
  pointer: Point | undefined
  readonly editing: Editing | null = null
  readonly finding: boolean = false
  readonly query: Query = NO_QUERY
  private matched: { snapshot: Snapshot; query: Query; found: Match[] } | null = null
  readonly dialog: Dialog | null = null
  readonly menu: Menu | null = null
  readonly starting: boolean = false
  readonly exporting: boolean = false
  readonly format: Format = 'pdf'
  readonly hidden = SHOWN
  readonly tab: 'Layers' | 'Assets' = 'Layers'
  readonly style: Props = {}
  readonly editingSwatch: string | null = null
  readonly renamingPage: string | null = null
  readonly openStyles: readonly string[] = []
  readonly viewport: Viewport | null = null
  readonly threading: { id: string; before: boolean } | null = null
  readonly placing: { hash: string; name: string; w: number; h: number; url: string }[] = []
  readonly pageId: string
  readonly back: string | null = null
  readonly overview: string[] | null = null
  readonly preflight: boolean = false
  readonly grids: boolean = true
  readonly vector: { id: string; mode: 'move' | 'add' | 'delete' | 'fill'; at: At[] } | null = null
  readonly cropping: string | null = null
  readonly inks = { on: 15, off: [] as string[], over: true, gamut: true }
  readonly previewed: Previewed | null = null
  readonly version: Version | null = null
  readonly pointerInk: number | null = null
  readonly file = UNTITLED
  readonly project: string | null = null
  readonly live: Live | null = null
  readonly others: ReadonlyMap<number, Other> = new Map()
  readonly home: boolean = false
  readonly dirty: boolean = false
  readonly status: ReactNode = ''
  readonly statusError: boolean = false
  readonly statusAction: { label: string; run: () => void } | null = null
  readonly autosaves: boolean = true
  readonly autosaveFailed: boolean = false
  private typing = false
  private quiet: ReturnType<typeof setTimeout> | undefined
  readonly copied: string | null = null
  readonly clip: string | null = null
  private copies: { ids: string[]; from: { x: number; y: number } } | null = null
  readonly groups: number = 0
  private savedAt: string
  private listeners = new Set<() => void>()
  private pointed = new Set<() => void>()

  view(viewport: Viewport | null) {
    this.w.viewport = viewport
  }

  get found(): Match[] {
    if (!this.finding) return []
    const m = this.matched
    if (m?.snapshot === this.snapshot && m.query === this.query) return m.found
    const found = matches(this.snapshot, this.query)
    this.matched = { snapshot: this.snapshot, query: this.query, found }
    return found
  }

  private get w() {
    return this as { -readonly [K in keyof Editor]: Editor[K] }
  }

  readonly engine: Engine

  constructor(engine: Engine) {
    this.engine = engine
    this.snapshot = this.read()
    this.pageId = firstPage(this.snapshot).id
    this.nodes = this.index()
    this.savedAt = engine.version()
    this.hyphenate()
  }

  load(bytes: Uint8Array, file = UNTITLED, dirty = false, updates: Uint8Array[] = []) {
    this.live?.end()
    this.engine.load(bytes, updates)
    Object.assign(this, {
      selection: [],
      tool: 'move',
      renaming: null,
      editingSwatch: null,
      renamingPage: null,
      openStyles: [],
      hover: null,
      guide: null,
      pen: null,
      editing: null,
      threading: null,
      overview: null,
      cropping: null,
      vector: null,
      copied: null,
      clip: null,
      copies: null,
    })
    this.set({ placing: [] })
    this.typing = false
    this.w.groups = 0
    this.w.snapshot = this.read()
    this.w.pageId = firstPage(this.snapshot).id
    this.w.nodes = this.index()
    this.saved(file, dirty ? '' : this.engine.version())
    this.hyphenate()
    this.layOutRest()
  }

  merge(bytes: Uint8Array, updates: Uint8Array[], file: Editor['file'], dirty: boolean) {
    if (this.version) this.preview(null)
    if (!this.change(() => this.engine.merge(bytes, updates))) this.saved(file, dirty ? '' : this.engine.version())
  }

  receive(updates: Uint8Array[], name = this.file.name) {
    const e = this.editing
    const text = () => {
      const n = e && this.nodes.get(e.id)?.node
      return n?.kind === 'text' ? this.storyOf(n).text : ''
    }
    const before = text()
    if (updates.length) this.change(() => this.engine.receive(updates))
    if (e && this.w.editing) this.w.editing = { ...e, ...carried(before, text(), e) }
    if (name !== this.file.name) this.w.file = { name, handle: null }
    this.emit()
  }

  private resting: ReturnType<typeof setTimeout> | undefined

  private layOutAll() {
    if (!this.snapshot.pages.some((p) => p.pending)) return
    clearTimeout(this.resting)
    this.engine.settle()
    this.w.snapshot = this.read()
    this.w.nodes = this.index()
  }

  private layOutRest() {
    clearTimeout(this.resting)
    const step = () => {
      const more = this.engine.settle(8)
      this.w.snapshot = this.read()
      this.w.nodes = this.index()
      this.emit()
      if (more) this.resting = setTimeout(step, 0)
      else this.hyphenate()
    }
    this.resting = setTimeout(step, 0)
  }

  saved(file: Editor['file'], version: string) {
    this.w.file = file
    this.savedAt = version
    this.w.dirty = this.engine.version() !== version
    this.emit()
  }

  get page() {
    const { pages, masters } = this.snapshot
    return pages.find((p) => p.id === this.pageId) ?? masters.find((p) => p.id === this.pageId) ?? firstPage(this.snapshot)
  }

  get spread(): Page[] {
    const { pages, spreads } = this.snapshot
    const ids = spreads.find((s) => s.includes(this.pageId))
    return ids ? ids.flatMap((id) => pages.find((p) => p.id === id) ?? []) : [this.page]
  }

  get sheets(): Page[] {
    const m = this.master
    return m && this.snapshot.facingPages ? [{ ...m, x: -m.width }, m] : this.spread
  }

  dx(id: string) {
    return this.nodes.get(id)?.page?.x ?? 0
  }

  shown(n: Node): Box {
    const [a = 1, b = 0, c = 0, d = 1, e = 0, f = 0] = this.engine.turn(n.id)
    const [cx, cy] = [n.x + n.w / 2, n.y + n.h / 2]
    const [x, y] = [a * cx + c * cy + e + this.dx(n.id), b * cx + d * cy + f]
    return { x: x - n.w / 2, y: y - n.h / 2, w: n.w, h: n.h, rotation: (Math.atan2(-b, a) * 180) / Math.PI }
  }

  local(id: string, p: Point): Point {
    const [a = 1, b = 0, c = 0, d = 1, e = 0, f = 0] = this.engine.turn(id)
    const [x, y] = [p.x - this.dx(id) - e, p.y - f]
    return { x: a * x + b * y, y: c * x + d * y }
  }

  turn(ids: string[], degrees: number, c: Point) {
    const [first] = ids
    if (first) this.apply({ type: 'turn', ids, by: degrees, about: [c.x - this.dx(first), c.y] })
  }

  private index() {
    const out = new Map<string, Entry>()
    for (const p of this.spread) index(p.children, undefined, out, p)
    return out
  }

  private settle() {
    const pages = new Set(this.selection.map((id) => this.nodes.get(id)?.page?.id))
    const [only] = pages
    if (pages.size === 1 && only && only !== this.pageId) this.w.pageId = only
  }

  get viewing() {
    return !!this.live && !this.live.edit
  }

  private refused() {
    if (this.viewing) this.fail('You can only view this project. Make a copy to edit it.')
    return this.viewing
  }

  masterOf(page: Page) {
    return this.snapshot.masters.find((m) => m.id === page.master)
  }

  apply(cmd: Command): string[] {
    if (this.refused()) return []
    this.endNudge()
    if (cmd.type === 'undo' || cmd.type === 'redo') {
      this.typing = false
      this.w.groups = 0
    }
    if (this.status) this.say('')
    try {
      const out = this.change(() => this.engine.apply(cmd))
      const notes = this.engine.notes()
      if (notes.length) this.say(notes.join('. '))
      return out
    } catch (e) {
      this.fail(`Could not ${verbs[cmd.type]}: ${(e as Error).message}.`)
      return []
    }
  }

  say = (status: ReactNode, action?: Editor['statusAction'], error = false) => {
    this.w.status = status
    this.w.statusError = error
    this.w.statusAction = action ?? null
    clearTimeout(this.quiet)
    if (status) this.quiet = setTimeout(() => this.say(''), 5000)
    this.emit()
  }

  fail = (status: ReactNode) => this.say(status, null, true)

  private nudged: string | null = null
  private nudging = false
  private nudgeTimer?: ReturnType<typeof setTimeout>

  private endNudge() {
    if (this.nudged === null || this.nudging) return
    clearTimeout(this.nudgeTimer)
    this.nudged = null
    this.endGroup()
  }

  nudge(dx: number, dy: number) {
    const key = this.selection.join()
    this.nudging = true
    try {
      if (this.nudged !== key) {
        this.nudging = false
        this.endNudge()
        this.nudging = true
        this.beginGroup()
        this.nudged = key
      }
      this.batch(() => {
        for (const n of this.movable()) this.apply({ type: 'setFrame', id: n.id, x: n.x + dx, y: n.y + dy, w: n.w, h: n.h })
      })
    } finally {
      this.nudging = false
    }
    clearTimeout(this.nudgeTimer)
    this.nudgeTimer = setTimeout(() => this.endNudge(), 1000)
  }

  beginGroup() {
    this.endNudge()
    if (this.w.groups++ === 0) this.engine.apply({ type: 'beginUndoGroup' })
  }

  endGroup() {
    if (this.groups > 0 && --this.w.groups === 0) this.engine.apply({ type: 'endUndoGroup' })
  }

  batch<T>(f: () => T): T {
    this.beginGroup()
    try {
      return f()
    } finally {
      this.endGroup()
    }
  }

  addFont(bytes: Uint8Array): Typeface {
    return this.change(() => this.engine.addFont(bytes))
  }

  setProfile(icc: Uint8Array | null) {
    if (this.refused()) return
    this.change(() => this.engine.setProfile(icc ?? undefined))
  }

  setToday(now: Date) {
    this.change(() => this.engine.setToday(now.getFullYear(), now.getMonth() + 1, now.getDate()))
  }

  removeFont(hash: string) {
    this.change(() => this.engine.removeFont(hash))
  }

  loadImage(bytes: Uint8Array<ArrayBuffer>, name: string, link = false) {
    if (this.refused()) return
    const { hash, width, height } = this.change(() => this.engine.addImage(bytes, link ? name : undefined))
    const [w, h] = [(width * PT_PER_IN) / 300, (height * PT_PER_IN) / 300]
    const fit = Math.min(1, this.page.width / w, this.page.height / h)
    this.setTool('move')
    this.set({ placing: [...this.placing, { hash, name, w: w * fit, h: h * fit, url: URL.createObjectURL(new Blob([bytes])) }] })
    return hash
  }

  preview(v: Version | null) {
    this.w.version = v
    this.change(() => this.engine.preview(v?.peer, v?.counter ?? 0))
    if (v?.page) this.showPage(v.page, this.back)
  }

  registerImage(bytes: Uint8Array) {
    return this.change(() => this.engine.registerImage(bytes)).hash
  }

  private read(): Snapshot {
    const s = this.engine.changes()
    const old = this.snapshot as Snapshot | undefined
    const sheets = new Map([...(old?.pages ?? []), ...(old?.masters ?? [])].map((p) => [p.id, p]))
    const keep = (p: Sheet | string): Page => {
      if (typeof p === 'string') return sheets.get(p)!
      const layers = new Map(sheets.get(p.id)?.children.map((n) => [n.id, n]))
      return { ...p, children: p.children.map((n) => (typeof n === 'string' ? layers.get(n)! : n)) }
    }
    const stories = new Map(Object.entries(old?.stories ?? {}))
    for (const [k, v] of Object.entries(s.stories)) {
      const o = stories.get(k)
      if (v === null) stories.delete(k)
      else if (!('at' in v)) stories.set(k, v)
      else {
        stories.set(k, {
          text: o!.text.slice(0, v.at) + v.text + o!.text.slice(v.at + v.cut),
          spans: [...o!.spans.slice(0, v.spansAt), ...v.spans, ...o!.spans.slice(v.spansAt + v.spansCut)],
        })
      }
    }
    return { ...s, pages: s.pages.map(keep), masters: s.masters.map(keep), stories: Object.fromEntries(stories) }
  }

  private change<T>(f: () => T): T {
    const at = this.snapshot.pages.findIndex((p) => p.id === this.pageId)
    let start = performance.now()
    try {
      return f()
    } finally {
      timed('apply', start)
      start = performance.now()
      this.w.snapshot = this.read()
      timed('snapshot', start)
      const { pages, masters } = this.snapshot
      if (!pages.some((p) => p.id === this.pageId) && !masters.some((p) => p.id === this.pageId)) {
        this.w.pageId = (pages[Math.min(at, pages.length - 1)] ?? firstPage(this.snapshot)).id
      }
      start = performance.now()
      this.w.nodes = this.index()
      timed('index', start)
      this.w.selection = this.selection.filter((id) => this.nodes.has(id))
      for (const [field, kind] of NODE_FIELDS) {
        const f = this[field]
        const n = f && this.nodes.get(typeof f === 'string' ? f : f.id)?.node
        if (f && (!n || (kind && n.kind !== kind))) this.w[field] = null
      }
      const n = this.editing && this.nodes.get(this.editing.id)?.node
      if (this.editing && n?.kind === 'text') {
        const len = this.storyOf(n).text.length
        this.w.editing = { ...this.editing, anchor: Math.min(this.editing.anchor, len), focus: Math.min(this.editing.focus, len) }
      }
      this.w.dirty = this.engine.version() !== this.savedAt
      this.follow()
      this.settle()
      this.emit()
      this.hyphenate()
    }
  }

  private hyphenate() {
    const wanted = this.engine.wantedPatterns()
    if (!wanted.length) return
    void patterns(wanted, (lang, bytes) => {
      if (!this.engine.wantedPatterns().includes(lang)) return
      const clean = !this.dirty
      this.change(() => this.engine.addPatterns(lang, bytes))
      if (clean) this.saved(this.file, this.engine.version())
    })
  }

  set(
    patch: Partial<
      Pick<
        Editor,
        | 'selection'
        | 'tool'
        | 'renaming'
        | 'pen'
        | 'editing'
        | 'threading'
        | 'placing'
        | 'overview'
        | 'preflight'
        | 'grids'
        | 'guide'
        | 'vector'
        | 'cropping'
        | 'inks'
        | 'previewed'
        | 'finding'
        | 'query'
        | 'dialog'
        | 'menu'
        | 'starting'
        | 'exporting'
        | 'format'
        | 'hidden'
        | 'tab'
        | 'style'
        | 'editingSwatch'
        | 'renamingPage'
        | 'openStyles'
        | 'home'
        | 'project'
        | 'live'
        | 'autosaves'
        | 'autosaveFailed'
        | 'clip'
      >
    >,
  ) {
    if (patch.tab || patch.hidden) patch = { renaming: null, ...patch }
    if (this.viewing) patch = Object.fromEntries(Object.entries(patch).filter(([k]) => !EDITING.has(k)))
    const leaves = this.editing && patch.selection && !patch.selection.includes(this.editing.id)
    if (this.vector && ((patch.selection && !patch.selection.includes(this.vector.id)) || (patch.tool && patch.tool !== 'move'))) patch = { vector: null, ...patch }
    if (this.cropping && ((patch.selection && !patch.selection.includes(this.cropping)) || (patch.tool && patch.tool !== 'move'))) patch = { cropping: null, ...patch }
    if (leaves && !('editing' in patch)) this.stopEditing()
    if (patch.editing) patch = { selection: [patch.editing.id], ...patch }
    if (patch.selection?.length) patch = { guide: null, ...patch }
    for (const p of this.placing) if (patch.placing && !patch.placing.includes(p)) URL.revokeObjectURL(p.url)
    if (patch.finding || patch.preflight) this.layOutAll()
    Object.assign(this, patch)
    this.follow()
    this.settle()
    this.emit()
  }

  storyOf(n: TextNode) {
    const story = this.snapshot.stories[n.story]
    if (!story) throw new Error(`story ${n.story} is missing`)
    return story
  }

  resize(nodes: Node[], mode: Resizing | 'autoFit') {
    this.batch(() => {
      for (const n of nodes) {
        if (n.kind !== 'text') continue
        const one = !n.prev && !n.next && (this.engine.textLine(n.id, 0)[1] ?? 0) >= this.storyOf(n).text.length
        const m = mode === 'autoFit' ? (one ? 'autoWidth' : 'autoHeight') : mode
        if ((m === 'autoWidth' && (n.prev || n.next)) || (m === 'autoHeight' && n.next)) continue
        this.apply({ type: 'set', id: n.id, sizing: textSizing(n.sizing, m) })
      }
    })
  }

  copy(ids: string[]) {
    this.apply({ type: 'copy', ids })
    const nodes = ids.map((id) => this.nodes.get(id)!.node)
    const copied = [...new Set(nodes.map((n) => (n.kind === 'text' ? plain(this.storyOf(n).text) : n.name)))].join('\n')
    this.w.copied = copied
    this.w.clip = this.engine.clip().toBase64()
    return copied
  }

  copyText(to: DataTransfer) {
    const e = this.editing
    if (!e) return
    const runs = this.engine.copyText(e.id, Math.min(e.anchor, e.focus), Math.max(e.anchor, e.focus))
    to.setData('text/plain', runs.map((r) => r.text).join(''))
    to.setData(RUNS, JSON.stringify(runs))
  }

  duplicate(ids: string[], step = true) {
    const [first] = ids
    if (!first) return
    const at = () => this.nodes.get(first)!.node
    const last = this.copies?.ids.join() === ids.join() && step ? this.copies.from : null
    const d = last ? { x: at().x - last.x, y: at().y - last.y } : { x: 0, y: 0 }
    const from = { x: at().x, y: at().y }
    const copies = this.apply({ type: 'duplicate', ids, by: [d.x, d.y] })
    this.copies = { ids: copies, from }
    this.set({ selection: copies })
  }

  paste(clip = this.clip) {
    if (clip && clip !== this.clip) {
      try {
        this.engine.takeClip(Uint8Array.fromBase64(clip))
      } catch (e) {
        return this.fail(`Could not paste the copied layers: ${(e as Error).message}.`)
      }
      this.w.clip = clip
    }
    const e = this.editing
    const p = this.pointer
    const [first] = this.selection
    const into = e && { id: e.id, range: [Math.min(e.anchor, e.focus), Math.max(e.anchor, e.focus)] as [number, number] }
    const at = !e && p ? ([p.x - (first ? this.dx(first) : this.page.x), p.y] as [number, number]) : null
    const ids = this.apply({ type: 'paste', above: this.selection, page: this.page.id, at, into })
    if (!into) return this.set({ selection: ids })
    const caret = into.range[0] + ids.length
    this.set({ editing: { id: into.id, anchor: caret, focus: caret } })
  }

  pasteText(text: string) {
    const [only, ...rest] = this.selection
    const one = only && !rest.length && this.nodes.get(only)?.node
    if (one && one.kind === 'text') return void this.apply({ type: 'setText', id: one.id, text })
    const page = this.page
    const id = this.batch(() => {
      const [id] = this.apply({ type: 'create', parent: page.id, kind: 'text', x: 0, y: 0, w: 0, h: 0 })
      if (!id) return
      this.apply({ type: 'setText', id, text })
      const n = () => this.nodes.get(id)!.node
      if (n().w > page.width * 0.8) this.apply({ type: 'setFrame', id, x: 0, y: 0, w: page.width * 0.8, h: n().h })
      this.apply({ type: 'setFrame', id, x: (page.width - n().w) / 2, y: (page.height - n().h) / 2, w: n().w, h: n().h })
      return id
    })
    if (id) this.set({ selection: [id] })
  }

  lookup(id: string) {
    for (const page of [...this.snapshot.pages, ...this.snapshot.masters]) {
      const entry = index(page.children, undefined, undefined, page).get(id)
      if (entry) return { ...entry, page }
    }
    return undefined
  }

  private follow() {
    const e = this.editing
    if (!e) return
    let frame: string
    try {
      frame = this.engine.textFrame(e.id, e.focus)
    } catch {
      return
    }
    if (frame === e.id && this.nodes.has(frame)) return
    const found = this.lookup(frame)
    if (!found) return
    this.w.pageId = found.page.id
    this.w.nodes = this.index()
    this.w.editing = { ...e, id: frame }
    this.w.selection = [frame]
  }

  showPage(id: string, back = this.snapshot.pages.some((p) => p.id === this.pageId) ? this.pageId : this.back) {
    if (id === this.pageId) return
    this.finishPen(false)
    this.stopEditing()
    const paged = [id, this.pageId].every((id) => this.snapshot.pages.some((p) => p.id === id))
    this.w.back = back
    this.w.pageId = id
    this.w.nodes = this.index()
    this.set({ selection: [], renaming: null, threading: paged ? this.threading : null })
  }

  deletePages(del: string[]) {
    const ids = this.snapshot.pages.map((p) => p.id)
    del = del.filter((id) => ids.includes(id))
    if (!del.length) return
    if (del.length >= ids.length) return this.fail('A document keeps at least 1 page.')
    const numbers = del.map((id) => ids.indexOf(id) + 1)
    const next = ids.find((id, i) => !del.includes(id) && i >= Math.min(...numbers) - 1) ?? ids.findLast((id) => !del.includes(id))!
    this.apply({ type: 'deletePages', ids: del })
    if (this.overview) this.set({ overview: [next] })
    this.say(`Deleted ${del.length === 1 ? `page ${numbers[0]}` : `${del.length} pages`}.`, { label: 'Undo', run: () => this.apply({ type: 'undo' }) })
  }

  get master() {
    return this.snapshot.masters.find((m) => m.id === this.pageId)
  }

  toggleOverview() {
    this.set({ overview: this.overview ? null : [this.pageId] })
  }

  togglePreflight() {
    this.w.pointerInk = null
    this.set({ preflight: !this.preflight })
  }

  exitMaster() {
    const { pages } = this.snapshot
    this.showPage(pages.find((p) => p.id === this.back)?.id ?? firstPage(this.snapshot).id)
  }

  editPath(id: string) {
    if (this.nodes.get(id)?.node.kind !== 'shape') return
    this.set({ selection: [id], vector: { id, mode: 'move', at: [] } })
  }

  knots(): Contour[] {
    const n = this.vector && this.nodes.get(this.vector.id)?.node
    return n?.kind === 'shape' ? contours(this.engine.pathOf(n.id)) : []
  }

  setKnots(cs: Contour[], at: At[] = []) {
    const v = this.vector!
    if (!cs.length) this.apply({ type: 'delete', ids: [v.id] })
    else {
      this.batch(() => {
        this.apply({ type: 'flatten', id: v.id })
        this.apply({ type: 'setPath', id: v.id, path: toPath(cs) })
      })
      this.set({ vector: { ...v, at } })
    }
  }

  setTool(tool: Tool) {
    this.finishPen(false)
    this.stopEditing()
    this.set({ tool, threading: null, placing: [] })
  }

  beginTyping() {
    if (this.typing) return
    this.typing = true
    this.beginGroup()
  }

  endTyping() {
    if (!this.typing) return
    this.typing = false
    this.endGroup()
  }

  stopEditing() {
    const e = this.editing
    if (!e) return
    this.endTyping()
    this.w.editing = null
    const n = this.nodes.get(e.id)?.node
    if (n?.kind === 'text' && !this.storyOf(n).text && !n.prev && !n.next && !n.cell) this.apply({ type: 'delete', ids: [e.id] })
    this.emit()
  }

  drawPen(pen: Pen) {
    const [first, second] = pen.anchors
    if (first && second && !pen.id) {
      this.beginGroup()
      const [id] = this.apply({ type: 'create', parent: pen.parent, kind: 'path', x: first.x, y: first.y, w: 0, h: 0 })
      if (id) pen = { ...pen, id }
      else this.endGroup()
    }
    this.set({ pen })
    if (pen.id) this.apply({ type: 'setPath', id: pen.id, path: penPath(pen.anchors, false) })
  }

  finishPen(closed: boolean) {
    const pen = this.pen
    if (!pen) return
    this.w.pen = null
    if (pen.id) {
      this.apply({ type: 'setPath', id: pen.id, path: penPath(pen.anchors, closed) })
      this.endGroup()
    }
    this.w.status = ''
    this.set({ tool: 'move', selection: pen.id ? [pen.id] : [] })
  }

  gesture = () => {
    this.finishPen(false)
    this.endTyping()
    this.beginGroup()
    const c = new AbortController()
    const end = () => {
      c.abort()
      this.endGroup()
    }
    window.addEventListener('pointerup', end, { signal: c.signal })
    window.addEventListener('pointercancel', end, { signal: c.signal })
  }

  changeable(nodes = this.selected()): Node[] {
    return this.viewing ? [] : nodes.filter((n) => !n.locked)
  }

  movable(): Node[] {
    return this.changeable().filter((n) => !isCell(n))
  }

  selected(): Node[] {
    return this.selection.flatMap((id) => this.nodes.get(id)?.node ?? [])
  }

  meet(others: Editor['others']) {
    const seen = (m: Editor['others']) => JSON.stringify([...m].map(([id, o]) => [id, o.name, o.page]))
    const moved = seen(others) === seen(this.others)
    this.w.others = others
    if (moved) this.point({})
    else this.emit()
  }

  point(patch: Partial<Pick<Editor, 'hover' | 'pointerInk' | 'dragging'>>) {
    Object.assign(this, patch)
    for (const l of this.pointed) l()
  }

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  subscribePointer = (listener: () => void) => {
    this.pointed.add(listener)
    return () => this.pointed.delete(listener)
  }

  private emit() {
    for (const l of this.listeners) l()
  }
}

export function onTrap(f: () => void) {
  for (const o of [Engine, Engine.prototype] as unknown as Record<string, unknown>[])
    for (const k of Object.getOwnPropertyNames(o)) {
      const m = o[k]
      if (k === 'constructor' || typeof m !== 'function') continue
      o[k] = function (this: unknown, ...a: unknown[]) {
        try {
          return m.apply(this, a) as unknown
        } catch (e) {
          if (e instanceof WebAssembly.RuntimeError || e instanceof RangeError) f()
          throw e
        }
      }
    }
}

export function useEditor<T>(editor: Editor, read: (e: Editor) => T): T {
  return useSyncExternalStore(editor.subscribe, () => read(editor))
}

export type Point = { x: number; y: number }

export function ends(n: Node): [Point, Point] | undefined {
  if (n.kind !== 'shape' || n.shape !== 'path' || n.path.length !== 6) return undefined
  const [, u0 = 0, v0 = 0, , u1 = 0, v1 = 0] = n.path
  return [
    { x: n.x + u0 * n.w, y: n.y + v0 * n.h },
    { x: n.x + u1 * n.w, y: n.y + v1 * n.h },
  ]
}

export function bounds(nodes: { x: number; y: number; w: number; h: number }[]) {
  const x = Math.min(...nodes.map((n) => n.x))
  const y = Math.min(...nodes.map((n) => n.y))
  const w = Math.max(...nodes.map((n) => n.x + n.w)) - x
  const h = Math.max(...nodes.map((n) => n.y + n.h)) - y
  return { x, y, w, h }
}

export function insertion(parent: Container, ids: string[], p: Point) {
  const horizontal = parent.kind === 'frame' && parent.direction === 'horizontal'
  const others = parent.children.filter((n) => !ids.includes(n.id))
  const flow = others.filter((n) => !n.absolute)
  const main = (n: Node) => (horizontal ? n.x + n.w / 2 : n.y + n.h / 2)
  const next = flow.find((n) => main(n) > (horizontal ? p.x : p.y))
  const index = next ? others.indexOf(next) : others.length
  const prev = flow[(next ? flow.indexOf(next) : flow.length) - 1]
  const at = next && prev ? (horizontal ? (prev.x + prev.w + next.x) / 2 : (prev.y + prev.h + next.y) / 2) : next ? (horizontal ? next.x : next.y) : prev ? (horizontal ? prev.x + prev.w : prev.y + prev.h) : horizontal ? parent.x : parent.y
  const line: [Point, Point] = horizontal
    ? [
        { x: at, y: parent.y },
        { x: at, y: parent.y + parent.h },
      ]
    : [
        { x: parent.x, y: at },
        { x: parent.x + parent.w, y: at },
      ]
  return { index, line }
}

export function firstPage({ pages }: Snapshot): Page {
  const [page] = pages
  if (!page) throw new Error('a document keeps one page')
  return page
}
