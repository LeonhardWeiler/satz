import { spanOf, picked, TABLE_ACTIONS } from './cells'
import type { ActionDef } from './commands'
import { Field, MenuButton, Section } from './controls'
import type { Editor } from './editor'
import type { Node } from './model'

export function TableSection({ editor, nodes }: { editor: Editor; nodes: Node[] }) {
  const s = spanOf(editor, nodes)
  if (!s) return null
  const { t, table, c0, c1, r0, r1 } = s
  const same = (sizes: number[], from: number, to: number) => {
    const [first = null, ...rest] = sizes.slice(from, to)
    return first !== null && rest.every((v) => Math.abs(v - first) < 1e-6) ? first : null
  }
  const size = (column: boolean, from: number, to: number, v: number) => {
    const sizes = (column ? table.columns : table.rows).map((x, i) => (i >= from && i < to ? v : x))
    editor.apply({ type: 'sizeTable', id: t.id, columns: column ? sizes : table.columns, rows: column ? table.rows : sizes })
  }
  const items = (list: ActionDef[]) => list.map((a) => ({ label: a.title, run: () => a.run(editor), disabled: a.can?.(editor) === false, danger: a.danger }))
  return (
    <Section
      title={`Table ${table.columns.length} × ${table.rows.length}`}
      actions={
        <>
          <MenuButton icon="plus" title="Insert rows or columns" items={items(Object.values(TABLE_ACTIONS).slice(0, 4))} />
          {picked(s) && <MenuButton icon="more" title="Cell options" items={items(Object.values(TABLE_ACTIONS).slice(4))} />}
        </>
      }
    >
      <div className="grid">
        <Field label="Column" title="Column width" unit="length" min={0.01} value={same(table.columns, c0, c1)} onCommit={(v) => size(true, c0, c1, v)} />
        <Field label="Row" title="Row height" unit="length" value={same(table.rows, r0, r1)} onCommit={(v) => size(false, r0, r1, v)} />
      </div>
    </Section>
  )
}
