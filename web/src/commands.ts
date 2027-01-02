import { align, alignId, ALIGNS, BOOLEANS, combinable, combine, least, type Align } from './align'
import type { Editor } from './editor'
import type { BooleanOp, Node, Props } from './model'
import { isCell, TABLE_ACTIONS, type TableActionId } from './cells'
import { DATE, format, insert, PAGE_NUMBER } from './textEdit'
import { copyProject, open, placeImages } from './file'
import { cycleFocus, quickExport, saveFile, showDialog, showPanel, togglePanel } from './session'
import { alpha, neutral, resolve, withAlpha } from './color'
import { scopeOf } from './editor'

export type ActionDef = {
  title: string
  keys: string
  group: string
  run: (editor: Editor) => void
  can?: (editor: Editor) => boolean
  typing?: 'any' | 'text'
  native?: true
  danger?: boolean
  views?: true
}

export function addPage(editor: Editor) {
  const pages = editor.snapshot.pages.map((p) => p.id)
  const [id] = editor.apply({ type: 'addPage', after: (editor.master ? pages.at(-1) : (editor.overview?.filter((id) => pages.includes(id)).at(-1) ?? editor.pageId)) ?? null })
  if (!id) return
  editor.showPage(id)
  if (editor.overview) editor.set({ overview: [id] })
}

const selected = (editor: Editor) => editor.selection.length > 0
const movable = (editor: Editor) => selected(editor) && !editor.selected().some(isCell)
const copy = (editor: Editor) => void navigator.clipboard.writeText(editor.copy(editor.selection)).catch((e: unknown) => editor.fail(`Could not copy: ${(e as Error).message}.`))
const wrap = (editor: Editor, by: { type: 'group'; frame: boolean } | { type: 'mask' | 'autoLayout' }) => {
  editor.stopEditing()
  if (selected(editor)) editor.set({ selection: editor.apply({ ...by, ids: editor.selection }) })
}
const flattens = (n: Node) => n.kind === 'shape' || (n.kind === 'text' && !n.prev && !n.next)
const each = (editor: Editor, f: (n: Node) => unknown, nodes = editor.selected()) => editor.batch(() => nodes.forEach(f))
const toggle = (editor: Editor, prop: 'hidden' | 'locked') => {
  const on = editor.selected().some((n) => !n[prop])
  each(editor, (n) => editor.apply({ type: 'set', id: n.id, [prop]: on }))
}
export const siblings = (editor: Editor) => (editor.nodes.get(editor.selection[0] ?? '')?.parent?.children ?? editor.page.children).map((n) => n.id)

function targets(editor: Editor) {
  const masters = new Set(editor.snapshot.masters.map((m) => m.id))
  const ids = editor.overview?.length ? editor.overview : [editor.pageId]
  return { pages: ids.filter((id) => !masters.has(id)), masters: ids.filter((id) => masters.has(id)) }
}

function reveal(editor: Editor, id: string | undefined, master: boolean) {
  if (!id) return
  editor.showPage(id)
  if (editor.overview) editor.set({ overview: master ? null : [id] })
}

const looseFill = (editor: Editor) => {
  const [node] = editor.selected()
  const at = node?.fills.findIndex((f) => f.type === 'solid' && (typeof f.color === 'number' || 'cmyk' in f.color)) ?? -1
  return node && at >= 0 ? { node, at } : null
}

function fillToSwatch(editor: Editor) {
  const loose = looseFill(editor)
  if (!loose) return
  const { node, at } = loose
  const fill = node.fills[at]!
  const color = resolve(fill.color, scopeOf(editor.snapshot, node.activeModes))
  const name = { next: 'Swatch' }
  editor.batch(() => {
    const [swatch] = editor.apply({ type: 'addSwatch', name, color: withAlpha(color, 100), spot: false })
    if (swatch) editor.apply({ type: 'set', id: node.id, fills: node.fills.with(at, { ...fill, color: { swatch, tint: 1, alpha: alpha(color) / 100 } }) })
  })
}

function newSwatch(editor: Editor) {
  const [node] = editor.selected()
  const fill = node?.fills.find((f) => f.type === 'solid')
  const color = node && fill ? resolve(fill.color, scopeOf(editor.snapshot, node.activeModes)) : neutral('black', editor.snapshot.colorMode)
  const name = { next: 'Swatch' }
  const [id] = editor.apply({ type: 'addSwatch', name, color, spot: false })
  if (!id) return
  showPanel(editor, 'left', 'Assets')
  editor.set({ editingSwatch: id })
}

function styleHere(editor: Editor) {
  const e = editor.editing
  const [only, ...rest] = editor.selected()
  const node = e ? editor.nodes.get(e.id)?.node : !rest.length ? only : undefined
  if (node?.kind !== 'text') return undefined
  let at = e ? Math.min(e.anchor, e.focus) : 0
  const span = editor.storyOf(node).spans.find((s) => (at -= s.len) < 0) ?? editor.storyOf(node).spans.at(-1)
  return editor.snapshot.textStyles.find((s) => s.id === span?.textStyle)
}

function addGrep(editor: Editor) {
  const style = styleHere(editor)
  const other = editor.snapshot.textStyles.find((s) => s.id !== style?.id)
  if (!style || !other) return
  editor.apply({ type: 'setTextStyle', id: style.id, grep: [...style.grep, { pattern: '\\d+', style: other.id }] })
  showPanel(editor, 'left', 'Assets')
  if (!editor.openStyles.includes(style.id)) editor.set({ openStyles: [...editor.openStyles, style.id] })
}

function history(editor: Editor, type: 'undo' | 'redo') {
  editor.endTyping()
  const given = editor.pen && !editor.pen.id
  editor.finishPen(false)
  if (!given) editor.apply({ type })
}

function jump(editor: Editor, to: (k: number, n: number) => number) {
  const { spreads } = editor.snapshot
  const k = spreads.findIndex((s) => s.includes(editor.pageId))
  const [id] = spreads[Math.max(0, Math.min(spreads.length - 1, to(k, spreads.length)))] ?? []
  if (id) editor.showPage(id)
}

function remove(editor: Editor) {
  if (!editor.guide) return editor.apply({ type: 'delete', ids: editor.selection })
  const { id, axis, index } = editor.guide
  const { guides } = editor.sheets.find((s) => s.id === id)!
  editor.apply({ type: 'setGuides', id, guides: { ...guides, [axis]: guides[axis].toSpliced(index, 1) } })
  editor.set({ guide: null })
}

const BOOLEAN_ACTIONS = Object.fromEntries(BOOLEANS.map(([op, title, , keys]) => [op, { title, keys, group: 'Arrange', run: (editor: Editor) => combine(editor, op), can: combinable }])) as Record<BooleanOp, ActionDef>
const ALIGN_ACTIONS = Object.fromEntries(ALIGNS.map(([how, title, , keys]) => [alignId(how), { title, keys, group: 'Align', run: (editor: Editor) => align(editor, how), can: (editor: Editor) => editor.selection.length >= least(how) }])) as Record<
  `align${Capitalize<Align>}`,
  ActionDef
>

const STYLE = ['fills', 'strokes', 'strokeWeight', 'strokeAlign', 'join', 'cap', 'lineStyle', 'opacity', 'blend', 'effects'] as const

const DEFINED = {
  newDocument: { title: 'New document', keys: 'Ctrl Alt N', group: 'File', views: true, run: (editor) => editor.set({ starting: true }), typing: 'any' },
  open: { title: 'Open', keys: 'Ctrl O', group: 'File', views: true, run: (editor) => void open(editor), typing: 'any' },
  save: { title: 'Save', keys: 'Ctrl S', group: 'File', views: true, run: (editor) => saveFile(editor, false), typing: 'any' },
  saveAs: { title: 'Save as', keys: 'Ctrl Shift S', group: 'File', views: true, run: (editor) => saveFile(editor, true), typing: 'any' },
  share: { title: 'Share', keys: 'Ctrl Alt O', group: 'File', views: true, run: (editor) => showDialog(editor, 'share'), can: (editor) => !!editor.project, typing: 'any' },
  placeImage: { title: 'Place image', keys: 'Ctrl Shift K', group: 'File', run: (editor) => void placeImages(editor), typing: 'any' },
  export: { title: 'Export', keys: 'Ctrl Shift E', group: 'File', views: true, run: (editor) => quickExport(editor), typing: 'any' },
  preflight: { title: 'Preflight', keys: 'Ctrl Alt Y', group: 'File', views: true, run: (editor) => editor.togglePreflight(), typing: 'any' },
  pageOverview: { title: 'Page overview', keys: '.', group: 'View', run: (editor) => editor.toggleOverview() },
  showOrHideLeftPanel: { title: 'Show or hide left panel', keys: 'Alt 1', group: 'View', run: (editor) => togglePanel(editor, 'left'), typing: 'any' },
  showOrHideRightPanel: { title: 'Show or hide right panel', keys: 'Alt 2', group: 'View', run: (editor) => togglePanel(editor, 'right'), typing: 'any' },
  showOrHideInterface: { title: 'Show or hide interface', keys: 'Shift W', group: 'View', run: (editor) => togglePanel(editor, 'ui') },
  focusNextArea: { title: 'Focus next area', keys: 'F6', group: 'View', run: () => cycleFocus(false), typing: 'any' },
  focusPreviousArea: { title: 'Focus previous area', keys: 'Shift F6', group: 'View', run: () => cycleFocus(true), typing: 'any' },
  showOrHideLayoutGrids: { title: 'Show or hide layout grids', keys: 'Shift G', group: 'View', run: (editor) => editor.set({ grids: !editor.grids }) },
  showOrHideRulers: { title: 'Show or hide rulers', keys: 'Shift R', group: 'View', run: (editor) => togglePanel(editor, 'rulers') },
  zoomToFit: { title: 'Zoom to fit', keys: 'Shift 1', group: 'View', run: (editor) => editor.viewport?.fit() },
  zoomToSelection: { title: 'Zoom to selection', keys: 'Shift 2', group: 'View', can: (editor) => editor.selection.length > 0, run: (editor) => editor.viewport?.fitSelection() },
  zoomTo100: { title: 'Zoom to 100%', keys: 'Ctrl 0', group: 'View', run: (editor) => editor.viewport?.zoomTo(1) },
  zoomIn: { title: 'Zoom in', keys: 'Ctrl +', group: 'View', run: (editor) => editor.viewport?.zoomBy(1.25) },
  zoomOut: { title: 'Zoom out', keys: 'Ctrl -', group: 'View', run: (editor) => editor.viewport?.zoomBy(1 / 1.25) },
  nextSpread: { title: 'Next spread', keys: 'PgDn', group: 'Pages', views: true, run: (editor) => jump(editor, (k) => k + 1) },
  previousSpread: { title: 'Previous spread', keys: 'PgUp', group: 'Pages', views: true, run: (editor) => jump(editor, (k) => k - 1) },
  firstSpread: { title: 'First spread', keys: 'Home', group: 'Pages', views: true, run: (editor) => jump(editor, () => 0) },
  lastSpread: { title: 'Last spread', keys: 'End', group: 'Pages', views: true, run: (editor) => jump(editor, (_, n) => n - 1) },
  addPage: { title: 'Add page', keys: 'Ctrl Alt P', group: 'Pages', run: addPage, typing: 'any' },
  deleteSelectedPages: {
    title: 'Delete selected pages',
    danger: true,
    keys: '',
    group: 'Pages',
    run: (editor) => {
      const { pages, masters } = targets(editor)
      if (masters.length) editor.apply({ type: 'deleteMasters', ids: masters })
      else editor.deletePages(pages)
    },
  },
  duplicatePage: {
    title: 'Duplicate page',
    keys: '',
    group: 'Pages',
    run: (editor) => {
      const { pages, masters } = targets(editor)
      const [master] = masters
      const [page] = pages
      const at = master ? { type: 'addMaster' as const, like: master, layers: true } : page ? { type: 'duplicatePage' as const, id: page } : null
      if (at) reveal(editor, editor.apply(at)[0], !!master)
    },
  },
  createMasterFromPage: {
    title: 'Create master from page',
    keys: '',
    group: 'Pages',
    can: (editor) => targets(editor).pages.length > 0,
    run: (editor) => {
      const [page] = targets(editor).pages
      if (page) reveal(editor, editor.apply({ type: 'addMaster', like: page, layers: true })[0], true)
    },
  },
  facingPagesOnOrOff: {
    title: 'Facing pages on or off',
    keys: '',
    group: 'Pages',
    run: (editor) => editor.apply({ type: 'setDocument', facingPages: !editor.snapshot.facingPages }),
  },
  newMaster: {
    title: 'New master',
    keys: '',
    group: 'Pages',
    run: (editor) => {
      const [id] = editor.apply({ type: 'addMaster', like: editor.pageId })
      if (id) editor.showPage(id)
      editor.set({ overview: null })
    },
  },
  undo: { title: 'Undo', keys: 'Ctrl Z', group: 'Edit', run: (editor) => history(editor, 'undo'), typing: 'text' },
  redo: { title: 'Redo', keys: 'Ctrl Shift Z', group: 'Edit', run: (editor) => history(editor, 'redo'), typing: 'text' },
  versionHistory: { title: 'Version history', keys: 'Ctrl Alt Z', group: 'Edit', run: (editor) => showDialog(editor, 'history'), typing: 'any' },
  findAndReplace: { title: 'Find and replace', keys: 'Ctrl F', group: 'Edit', run: (editor) => editor.set({ finding: true }), typing: 'any' },
  copy: { title: 'Copy', keys: 'Ctrl C', group: 'Edit', views: true, can: selected, native: true, run: copy },
  cut: {
    title: 'Cut',
    keys: 'Ctrl X',
    group: 'Edit',
    can: movable,
    native: true,
    run: (editor) => {
      copy(editor)
      editor.apply({ type: 'delete', ids: editor.selection })
    },
  },
  paste: { title: 'Paste', keys: 'Ctrl V', group: 'Edit', native: true, run: (editor) => editor.paste() },
  duplicate: { title: 'Duplicate', keys: 'Ctrl D', group: 'Edit', can: movable, run: (editor) => editor.duplicate(editor.selection) },
  delete: { title: 'Delete', keys: 'Del', group: 'Edit', can: (editor) => movable(editor) || !!editor.guide, run: remove, danger: true },
  selectAll: { title: 'Select all', keys: 'Ctrl A', group: 'Edit', views: true, can: (editor) => editor.page.children.length > 0, run: (editor) => editor.set({ selection: siblings(editor) }) },
  selectNone: { title: 'Select none', keys: '', group: 'Edit', views: true, run: (editor) => editor.set({ selection: [] }) },
  group: { title: 'Group', keys: 'Ctrl G', group: 'Arrange', can: movable, run: (editor) => wrap(editor, { type: 'group', frame: false }) },
  frameSelection: { title: 'Frame selection', keys: 'Ctrl Alt G', group: 'Arrange', can: movable, run: (editor) => wrap(editor, { type: 'group', frame: true }) },
  ungroup: {
    title: 'Ungroup',
    keys: 'Ctrl Shift G',
    group: 'Arrange',
    can: (editor) => editor.selected().some((n) => n.kind === 'group' || n.kind === 'frame'),
    run: (editor) => editor.set({ selection: editor.apply({ type: 'ungroup', ids: editor.selection }) }),
  },
  useAsMask: { title: 'Use as mask', keys: 'Ctrl Alt M', group: 'Arrange', can: movable, run: (editor) => wrap(editor, { type: 'mask' }) },
  flatten: {
    title: 'Flatten',
    keys: 'Ctrl E',
    group: 'Arrange',
    can: (editor) => movable(editor) && editor.selected().some(flattens),
    run: (editor) => each(editor, (n) => flattens(n) && editor.apply({ type: 'flatten', id: n.id })),
  },
  flipHorizontal: { title: 'Flip horizontal', keys: 'Shift H', group: 'Arrange', run: (editor) => each(editor, (n) => editor.apply({ type: 'flip', id: n.id, vertical: false }), editor.changeable()) },
  flipVertical: { title: 'Flip vertical', keys: 'Shift V', group: 'Arrange', run: (editor) => each(editor, (n) => editor.apply({ type: 'flip', id: n.id, vertical: true }), editor.changeable()) },
  addAutoLayout: { title: 'Add auto layout', keys: 'Shift A', group: 'Arrange', can: movable, run: (editor) => wrap(editor, { type: 'autoLayout' }) },
  removeAutoLayout: { title: 'Remove auto layout', keys: 'Alt Shift A', group: 'Arrange', run: (editor) => each(editor, (n) => n.direction !== 'none' && editor.apply({ type: 'set', id: n.id, direction: 'none' })) },
  bringForward: { title: 'Bring forward', keys: 'Ctrl ]', group: 'Arrange', can: movable, run: (editor) => editor.apply({ type: 'order', ids: editor.selection, to: 'forward' }) },
  bringToFront: { title: 'Bring to front', keys: 'Ctrl Shift ]', group: 'Arrange', can: movable, run: (editor) => editor.apply({ type: 'order', ids: editor.selection, to: 'front' }) },
  sendBackward: { title: 'Send backward', keys: 'Ctrl [', group: 'Arrange', can: movable, run: (editor) => editor.apply({ type: 'order', ids: editor.selection, to: 'backward' }) },
  sendToBack: { title: 'Send to back', keys: 'Ctrl Shift [', group: 'Arrange', can: movable, run: (editor) => editor.apply({ type: 'order', ids: editor.selection, to: 'back' }) },
  hide: { title: 'Hide', keys: 'Ctrl Shift H', group: 'Arrange', run: (editor) => toggle(editor, 'hidden') },
  lock: { title: 'Lock', keys: 'Ctrl Shift L', group: 'Arrange', run: (editor) => toggle(editor, 'locked') },
  copyStyle: {
    title: 'Copy style',
    keys: '',
    group: 'Edit',
    can: (editor) => editor.selection.length > 0,
    run: (editor) => {
      const n = editor.selected()[0] as Props
      editor.set({ style: Object.fromEntries(STYLE.filter((k) => k in n).map((k) => [k, n[k]])) })
    },
  },
  pasteStyle: {
    title: 'Paste style',
    keys: '',
    group: 'Edit',
    can: (editor) => selected(editor) && Object.keys(editor.style).length > 0,
    run: (editor) => editor.batch(() => editor.selected().forEach((n) => editor.apply({ type: 'set', id: n.id, ...editor.style }))),
  },
  rename: {
    title: 'Rename',
    keys: 'F2',
    group: 'Edit',
    can: selected,
    run: (editor) => {
      showPanel(editor, 'left', 'Layers')
      editor.set({ renaming: editor.selection[0] ?? null })
    },
  },
  resetToMaster: {
    title: 'Reset to master',
    keys: '',
    group: 'Pages',
    can: (editor) => editor.selected().some((n) => n.overrideOf) || (!editor.selection.length && editor.page.detached.length > 0),
    run: (editor) => {
      const ids = editor.selected().flatMap((n) => (n.overrideOf ? [n.id] : []))
      editor.apply({ type: 'resetToMaster', ids: ids.length || editor.selection.length ? ids : [editor.page.id] })
    },
  },
  applySizeToAllPages: {
    title: 'Apply size to all pages',
    keys: '',
    group: 'Pages',
    can: (editor) => !editor.master && editor.snapshot.pages.some((p) => p.width !== editor.page.width || p.height !== editor.page.height || p.bleed !== editor.page.bleed),
    run: (editor) => {
      const { width, height, bleed } = editor.page
      editor.batch(() => editor.snapshot.pages.forEach((p) => editor.apply({ type: 'setPage', id: p.id, width, height, bleed })))
    },
  },
  applyGridsToAllPages: {
    title: 'Apply grids to all pages',
    keys: '',
    group: 'Pages',
    can: (editor) => !editor.master && editor.snapshot.pages.some((p) => JSON.stringify(p.grids) !== JSON.stringify(editor.page.grids)),
    run: (editor) => {
      const { grids } = editor.page
      editor.batch(() => editor.snapshot.pages.forEach((p) => editor.apply({ type: 'setGrids', id: p.id, grids })))
    },
  },
  newSwatch: { title: 'New swatch', keys: '', group: 'Edit', run: newSwatch },
  addGrepStyle: { title: 'Add GREP style', keys: '', group: 'Text', can: (editor) => !!styleHere(editor) && editor.snapshot.textStyles.length > 1, run: addGrep },
  insertCharacter: {
    title: 'Insert character',
    keys: '',
    group: 'Text',
    can: (editor) => !!editor.editing,
    run: (editor) => {
      showPanel(editor, 'right')
      showDialog(editor, 'glyphs')
    },
  },
  renameMaster: {
    title: 'Rename master',
    keys: '',
    group: 'Pages',
    can: (editor) => targets(editor).masters.length > 0,
    run: (editor) => {
      const [m] = targets(editor).masters
      if (m) editor.set({ overview: [m], renamingPage: m })
    },
  },
  addFillToSwatches: { title: 'Add fill to swatches', keys: '', group: 'Edit', can: (editor) => looseFill(editor) !== null, run: fillToSwatch },
  addTableOfContents: {
    title: 'Add table of contents',
    keys: '',
    group: 'Text',
    can: (editor) => {
      const [node, ...rest] = editor.selected()
      return !rest.length && node?.kind === 'text' && !node.toc.length && editor.snapshot.textStyles.length > 0
    },
    run: (editor) => {
      const [node] = editor.selected()
      const [first] = editor.snapshot.textStyles
      if (node && first) editor.apply({ type: 'toc', id: node.id, styles: [first.id] })
    },
  },
  ...BOOLEAN_ACTIONS,
  ...ALIGN_ACTIONS,
  makeCopy: { title: 'Make a copy', keys: '', group: 'File', views: true, run: (editor) => void copyProject(editor), typing: 'any' },
  colorModeCmykOrRgb: {
    title: 'Color mode CMYK or RGB',
    keys: '',
    group: 'File',
    run: (editor) => editor.apply({ type: 'setDocument', colorMode: editor.snapshot.colorMode === 'cmyk' ? 'rgb' : 'cmyk' }),
  },
  bold: { title: 'Bold', keys: 'Ctrl B', group: 'Text', run: (editor) => format(editor, { face: 'b' }), typing: 'text' },
  italic: { title: 'Italic', keys: 'Ctrl I', group: 'Text', run: (editor) => format(editor, { face: 'i' }), typing: 'text' },
  underline: { title: 'Underline', keys: 'Ctrl U', group: 'Text', run: (editor) => format(editor, { textDecoration: 'underline' }), typing: 'text' },
  strikethrough: { title: 'Strikethrough', keys: 'Ctrl Shift X', group: 'Text', run: (editor) => format(editor, { textDecoration: 'strikethrough' }), typing: 'text' },
  alignTextLeft: { title: 'Align text left', keys: 'Ctrl Alt L', group: 'Text', run: (editor) => format(editor, { textAlign: 'left' }), typing: 'text' },
  alignTextCenter: { title: 'Align text center', keys: 'Ctrl Alt T', group: 'Text', run: (editor) => format(editor, { textAlign: 'center' }), typing: 'text' },
  alignTextRight: { title: 'Align text right', keys: 'Ctrl Alt R', group: 'Text', run: (editor) => format(editor, { textAlign: 'right' }), typing: 'text' },
  justifyText: { title: 'Justify text', keys: 'Ctrl Alt J', group: 'Text', run: (editor) => format(editor, { textAlign: 'justify' }), typing: 'text' },
  increaseFontSize: { title: 'Increase font size', keys: 'Ctrl Shift .', group: 'Text', run: (editor) => format(editor, { size: 1 }), typing: 'text' },
  decreaseFontSize: { title: 'Decrease font size', keys: 'Ctrl Shift ,', group: 'Text', run: (editor) => format(editor, { size: -1 }), typing: 'text' },
  autoHeight: { title: 'Auto height', keys: 'Ctrl Alt H', group: 'Text', run: (editor) => editor.resize(editor.selected(), 'autoHeight'), typing: 'text' },
  autoFit: { title: 'Auto fit', keys: 'Ctrl Alt C', group: 'Text', run: (editor) => editor.resize(editor.selected(), 'autoFit'), typing: 'text' },
  insertPageNumber: { title: 'Insert page number', keys: 'Ctrl Alt Shift N', group: 'Text', run: (editor) => insert(editor, PAGE_NUMBER), can: (editor) => !!editor.editing, typing: 'text' },
  insertDate: { title: 'Insert date', keys: '', group: 'Text', run: (editor) => insert(editor, DATE), can: (editor) => !!editor.editing },
  ...TABLE_ACTIONS,
  moveTool: { title: 'Move tool', keys: 'V', group: 'Tools', run: (editor) => editor.setTool('move') },
  frameTool: { title: 'Frame tool', keys: 'F', group: 'Tools', run: (editor) => editor.setTool('frame') },
  rectangleTool: { title: 'Rectangle tool', keys: 'R', group: 'Tools', run: (editor) => editor.setTool('rect') },
  ellipseTool: { title: 'Ellipse tool', keys: 'O', group: 'Tools', run: (editor) => editor.setTool('ellipse') },
  lineTool: { title: 'Line tool', keys: 'L', group: 'Tools', run: (editor) => editor.setTool('line') },
  polygonTool: { title: 'Polygon tool', keys: 'Y', group: 'Tools', run: (editor) => editor.setTool('polygon') },
  starTool: { title: 'Star tool', keys: 'S', group: 'Tools', run: (editor) => editor.setTool('star') },
  penTool: { title: 'Pen tool', keys: 'P', group: 'Tools', run: (editor) => editor.setTool('pen') },
  textTool: { title: 'Text tool', keys: 'T', group: 'Tools', run: (editor) => editor.setTool('text') },
  eyedropper: { title: 'Eyedropper', keys: 'I', group: 'Tools', run: (editor) => editor.setTool('eyedropper') },
  commandPalette: { title: 'Command palette', keys: 'Ctrl K', group: 'View', run: (editor) => showDialog(editor, 'palette'), typing: 'any' },
  keyboardShortcuts: { title: 'Keyboard shortcuts', keys: '?', group: 'View', run: (editor) => showDialog(editor, 'help') },
  settings: { title: 'Settings', keys: 'Ctrl ,', group: 'View', run: (editor) => showDialog(editor, 'settings'), typing: 'any' },
} satisfies Record<string, ActionDef>

export type ActionId = keyof typeof DEFINED
export type Action = ActionDef & { id: ActionId }
export const ACTIONS = Object.fromEntries(Object.entries(DEFINED).map(([id, a]) => [id, { ...a, id }])) as { [K in ActionId]: ActionDef & { id: K } }
export const ACTION_LIST: Action[] = Object.values(ACTIONS)
export const actionOf = (id: string): Action | undefined => (Object.hasOwn(ACTIONS, id) ? ACTIONS[id as ActionId] : undefined)

const ONLY_WHEN_ABLE = new Set<ActionId>(['resetToMaster', ...(Object.keys(TABLE_ACTIONS) as TableActionId[]), ...BOOLEANS.map((b) => b[0])])

const GROUP_CAN: Record<string, (editor: Editor) => boolean> = {
  Arrange: selected,
  Text: (editor) => !!editor.editing || editor.selected().some((n) => n.kind === 'text'),
}

export const able = (editor: Editor, a: ActionDef) => (!editor.viewing || a.views || a.group === 'View') && ((a.can ?? GROUP_CAN[a.group])?.(editor) ?? true)
export const offered = (editor: Editor, a: Action) => able(editor, a) || !(editor.viewing || ONLY_WHEN_ABLE.has(a.id))

export type MenuEntry = ActionId | 'Transform' | 'Table' | null

export const MENU: Record<'selected' | 'transform' | 'table' | 'zoom' | 'none', MenuEntry[]> = {
  selected: ['cut', 'copy', 'paste', 'duplicate', null, 'group', 'ungroup', 'addAutoLayout', 'Transform', 'Table', null, 'bringToFront', 'sendToBack', 'resetToMaster', null, 'rename', 'hide', 'lock', null, 'delete'],
  transform: ['useAsMask', 'flatten', 'flipHorizontal', 'flipVertical', 'alignTidy', ...BOOLEANS.map((b) => b[0])],
  table: Object.keys(TABLE_ACTIONS) as TableActionId[],
  zoom: ['zoomToFit', 'zoomTo100', 'zoomToSelection', null, 'zoomIn', 'zoomOut'],
  none: ['paste', 'selectAll', null, 'undo', 'redo', null, 'zoomToFit', 'showOrHideRulers', 'showOrHideLeftPanel', 'showOrHideRightPanel', 'addPage', 'pageOverview', null, 'commandPalette', 'keyboardShortcuts', 'settings'],
}
