import { readFileSync } from 'node:fs'
import { expect, test } from 'vite-plus/test'
import { TABLE_ACTIONS, type TableActionId } from './cells'
import { able, ACTIONS } from './commands'
import { Editor, firstPage } from './editor'
import { Engine, initSync } from './engine/engine'
import type { TextNode } from './model'
import { handleTextKey } from './textEdit'

test('rows and columns are deleted only while the selection leaves 1 of them', () => {
  initSync({ module: readFileSync(new URL('engine/engine_bg.wasm', import.meta.url)) })
  const editor = new Editor(Engine.sample())
  const [t = ''] = editor.apply({ type: 'create', parent: firstPage(editor.snapshot).id, kind: 'table', x: 0, y: 0, w: 100, h: 50 })
  const table = editor.nodes.get(t)!.node
  const cells = 'children' in table ? table.children.map((c) => c.id) : []
  const can = (id: TableActionId) => TABLE_ACTIONS[id].can!(editor)
  editor.set({ selection: cells })
  expect([can('deleteRows'), can('deleteColumns')]).toEqual([false, false])
  editor.set({ selection: cells.slice(0, 1) })
  expect([can('deleteRows'), can('deleteColumns')]).toEqual([true, true])
})

test('a cell cannot be taken out of its table, alone or with other layers', () => {
  initSync({ module: readFileSync(new URL('engine/engine_bg.wasm', import.meta.url)) })
  const editor = new Editor(Engine.blank(100, 100, 1, false))
  const make = (kind: 'table' | 'rect') => editor.apply({ type: 'create', parent: editor.page.id, kind, x: 0, y: 0, w: 60, h: 30 })[0]!
  const [t, rect] = [make('table'), make('rect')]
  const table = editor.nodes.get(t)!.node
  const [cell = ''] = 'children' in table ? table.children.map((c) => c.id) : []
  const ids = ['cut', 'duplicate', 'delete', 'group', 'frameSelection', 'useAsMask', 'flatten', 'addAutoLayout', 'bringForward', 'bringToFront', 'sendBackward', 'sendToBack'] as const
  const can = () => new Set(ids.map((id) => able(editor, ACTIONS[id])))
  for (const selection of [[cell], [cell, rect]]) {
    editor.set({ selection })
    expect(can()).toEqual(new Set([false]))
  }
  expect(editor.movable().map((n) => n.id)).toEqual([rect])
  editor.set({ selection: [rect] })
  expect(can()).toEqual(new Set([true]))
})

test('tab moves to the next cell in a table and types a tab elsewhere', () => {
  initSync({ module: readFileSync(new URL('engine/engine_bg.wasm', import.meta.url)) })
  const editor = new Editor(Engine.blank(100, 100, 1, false))
  const page = editor.page.id
  const press = () => handleTextKey(editor, { key: 'Tab', shiftKey: false } as KeyboardEvent)
  const [text = ''] = editor.apply({ type: 'create', parent: page, kind: 'text', x: 0, y: 0, w: 50, h: 20 })
  editor.apply({ type: 'editText', id: text, range: [0, 0], text: 'ab' })
  editor.set({ selection: [text], editing: { id: text, anchor: 1, focus: 1 } })
  expect(press()).toBe(true)
  expect(editor.storyOf(editor.nodes.get(text)!.node as TextNode).text).toBe('a\tb')
  const [t = ''] = editor.apply({ type: 'create', parent: page, kind: 'table', x: 0, y: 30, w: 100, h: 50 })
  const table = editor.nodes.get(t)!.node
  const [first = '', second] = 'children' in table ? table.children.map((c) => c.id) : []
  editor.set({ selection: [first], editing: { id: first, anchor: 0, focus: 0 } })
  press()
  expect(editor.editing?.id).toBe(second)
})
