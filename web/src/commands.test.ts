import { readFileSync } from 'node:fs'
import { expect, test, vi } from 'vite-plus/test'
import { ACTION_LIST, ACTIONS } from './commands'
import { Editor } from './editor'
import { Engine, initSync } from './engine/engine'

test('every shortcut is canonical and belongs to one action', () => {
  const keys = ACTION_LIST.map((a) => a.keys).filter(Boolean)
  expect(keys.filter((k) => !/^(Ctrl )?(Alt )?(Shift )?\S+$/.test(k))).toEqual([])
  expect(keys.filter((k, i) => keys.indexOf(k) !== i)).toEqual([])
})

test('titles are sentence case without a period and single letters only pick tools', () => {
  expect(ACTION_LIST.map((a) => a.title).filter((t) => /\.$|^[a-z]| [A-Z][a-z]/.test(t))).toEqual([])
  expect(ACTION_LIST.filter((a) => /^[A-Z]$/.test(a.keys) && a.group !== 'Tools').map((a) => a.title)).toEqual([])
})

test('paste style needs a copied style and a selection', () => {
  const node = { id: 'a', fills: [], opacity: 0.5 }
  const shared = { style: {} }
  const editor = (selection: string[]) =>
    ({
      selection,
      selected: () => (selection.length ? [node] : []),
      get style() {
        return shared.style
      },
      set: (p: { style: object }) => Object.assign(shared, p),
    }) as unknown as Editor
  expect(ACTIONS.pasteStyle.can!(editor(['a']))).toBe(false)
  ACTIONS.copyStyle.run(editor(['a']))
  expect(ACTIONS.pasteStyle.can!(editor(['a']))).toBe(true)
  expect(ACTIONS.pasteStyle.can!(editor([]))).toBe(false)
})

test('page commands on an open master act on that master', () => {
  const applied: unknown[] = []
  const editor = {
    snapshot: { pages: [{ id: 'p1' }, { id: 'p2' }], masters: [{ id: 'm' }] },
    pageId: 'm',
    master: { id: 'm' },
    overview: null,
    apply: (c: unknown) => (applied.push(c), []),
    deletePages: (ids: string[]) => applied.push({ deletePages: ids }),
    showPage: () => {},
    set: () => {},
    batch: (f: () => unknown) => f(),
  } as unknown as Editor
  ACTIONS.deleteSelectedPages.run(editor)
  ACTIONS.duplicatePage.run(editor)
  expect(applied).toEqual([
    { type: 'deleteMasters', ids: ['m'] },
    { type: 'addMaster', like: 'm', layers: true },
  ])
})

test('page commands in the overview act on the pages and masters selected there', () => {
  const applied: unknown[] = []
  const editor = {
    snapshot: { pages: [{ id: 'p1' }, { id: 'p2' }], masters: [{ id: 'm' }] },
    pageId: 'p1',
    overview: ['p2', 'm'],
    apply: (c: unknown) => (applied.push(c), []),
    deletePages: (ids: string[]) => applied.push({ deletePages: ids }),
    showPage: () => {},
    set: () => {},
    batch: (f: () => unknown) => f(),
  } as unknown as Editor
  ACTIONS.createMasterFromPage.run(editor)
  ACTIONS.duplicatePage.run(editor)
  ACTIONS.deleteSelectedPages.run(editor)
  expect(applied).toEqual([
    { type: 'addMaster', like: 'p2', layers: true },
    { type: 'addMaster', like: 'm', layers: true },
    { type: 'deleteMasters', ids: ['m'] },
  ])
})

test('add page goes after the last page selected in the overview, else after the current page', () => {
  const applied: unknown[] = []
  const editor = (overview: string[] | null, master = false) =>
    ({ snapshot: { pages: [{ id: 'p1' }, { id: 'p2' }, { id: 'p3' }] }, pageId: master ? 'm' : 'p1', master: master ? { id: 'm' } : undefined, overview, apply: (c: unknown) => (applied.push(c), []), showPage: () => {} }) as unknown as Editor
  const add = ACTIONS.addPage
  add.run(editor(null))
  add.run(editor(['p2', 'm']))
  add.run(editor(['m']))
  add.run(editor(null, true))
  expect(applied).toEqual(['p1', 'p2', 'p1', 'p3'].map((after) => ({ type: 'addPage', after })))
})

test('order, frame, auto layout and swatch commands change the selected layer', () => {
  initSync({ module: readFileSync(new URL('engine/engine_bg.wasm', import.meta.url)) })
  const editor = new Editor(Engine.blank(100, 100, 1, false))
  const ids = [0, 20, 40].map((x) => editor.apply({ type: 'create', parent: editor.pageId, kind: 'rect', x, y: 0, w: 10, h: 10 })[0]!)
  const order = () => editor.page.children.map((n) => ids.indexOf(n.id))
  editor.set({ selection: [ids[0]!] })
  ACTIONS.bringToFront.run(editor)
  expect(order()).toEqual([1, 2, 0])
  ACTIONS.sendBackward.run(editor)
  expect(order()).toEqual([1, 0, 2])
  ACTIONS.sendToBack.run(editor)
  expect(order()).toEqual([0, 1, 2])

  editor.apply({ type: 'set', id: ids[0]!, fills: [{ ...editor.selected()[0]!.fills[0]!, color: { cmyk: [0, 1, 1, 0], alpha: 0.5 } }] })
  ACTIONS.addFillToSwatches.run(editor)
  const [swatch] = editor.snapshot.swatches
  expect(swatch!.color).toEqual({ cmyk: [0, 1, 1, 0], alpha: 1 })
  expect(editor.selected()[0]!.fills[0]!.color).toEqual({ swatch: swatch!.id, tint: 1, alpha: 0.5 })
  expect(ACTIONS.addFillToSwatches.can!(editor)).toBe(false)

  ACTIONS.frameSelection.run(editor)
  const [frame] = editor.selected()
  expect(frame).toMatchObject({ kind: 'frame', children: [{ id: ids[0] }] })
  editor.apply({ type: 'set', id: frame!.id, direction: 'vertical' })
  ACTIONS.removeAutoLayout.run(editor)
  expect(editor.selected()[0]!.direction).toBe('none')
  ACTIONS.selectNone.run(editor)
  expect(editor.selection).toEqual([])
})

test('grouping a text left empty selects nothing and a threaded text does not flatten', () => {
  initSync({ module: readFileSync(new URL('engine/engine_bg.wasm', import.meta.url)) })
  const editor = new Editor(Engine.blank(100, 100, 1, false))
  const text = () => editor.apply({ type: 'create', parent: editor.pageId, kind: 'text', x: 0, y: 0, w: 30, h: 10 })[0]!
  const empty = text()
  editor.set({ selection: [empty], editing: { id: empty, anchor: 0, focus: 0 } })
  ACTIONS.group.run(editor)
  expect([editor.selection, editor.page.children]).toEqual([[], []])

  const [from, to] = [text(), text()]
  editor.set({ selection: [from] })
  expect(ACTIONS.flatten.can!(editor)).toBe(true)
  editor.apply({ type: 'thread', from, to })
  expect(ACTIONS.flatten.can!(editor)).toBe(false)
})

test('custom shortcuts stored under a title move to the action id', async () => {
  const { byId } = await import('./keys')
  expect(byId({ 'Zoom to 100%': 'Ctrl 1', zoomIn: 'Ctrl =', Gone: 'X' })).toEqual({ zoomTo100: 'Ctrl 1', zoomIn: 'Ctrl =' })
})

test('dialogs, find and panels open through the editor without a mounted app', () => {
  initSync({ module: readFileSync(new URL('engine/engine_bg.wasm', import.meta.url)) })
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }))
  const editor = new Editor(Engine.sample())
  ACTIONS.findAndReplace.run(editor)
  ACTIONS.settings.run(editor)
  ACTIONS.newDocument.run(editor)
  ACTIONS.showOrHideRulers.run(editor)
  expect([editor.finding, editor.dialog, editor.starting, editor.hidden.rulers]).toEqual([true, 'settings', true, true])
  const story = Object.keys(editor.snapshot.stories)[0]!
  const text = editor.snapshot.stories[story]!.text
  editor.set({ query: { ...editor.query, find: text.slice(0, 3) } })
  expect(editor.found.length).toBeGreaterThan(0)
  editor.set({ finding: false })
  expect(editor.found).toEqual([])
  vi.unstubAllGlobals()
})

test('a panel sends only commands an action covers or that edit one item in it', () => {
  const sent = /(?:apply|batch|wrap)\((?:editor, )?\s*\[?\s*\{\s*type: '(\w+)'/g
  const types = (files: string[]) => new Set(files.flatMap((f) => [...readFileSync(new URL(f, import.meta.url), 'utf8').matchAll(sent)].map((m) => m[1]!)))
  const panels = Object.keys(import.meta.glob('./*.tsx'))
  const actions = types(['./commands.ts'])
  const item = new Set([
    'addCollection',
    'addMode',
    'addTextStyle',
    'addVariable',
    'bind',
    'create',
    'deleteMode',
    'deleteSwatch',
    'deleteTextStyle',
    'deleteVariable',
    'duplicateVariable',
    'editText',
    'embed',
    'fillArea',
    'fitImage',
    'format',
    'move',
    'movePages',
    'override',
    'pasteText',
    'placeImage',
    'replaceAll',
    'restore',
    'restyle',
    'rotate',
    'scaleText',
    'setFrame',
    'setMaster',
    'setMode',
    'setPath',
    'setSection',
    'setSwatch',
    'setVariable',
    'sizeTable',
    'unanchor',
    'undo',
    'unthread',
    'useMaster',
    'useMode',
  ])
  expect([...types(panels)].filter((t) => !actions.has(t) && !item.has(t))).toEqual([])
})
