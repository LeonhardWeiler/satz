import { useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { fromRgb, neutral, resolve, rgb, type Color } from './color'
import { Chip, NO_SCOPE, Picker, SwatchOption } from './ColorPicker'
import { ContextMenu } from './ContextMenu'
import { Button, Check, Listbox, NameInput, nextName, Section } from './controls'
import { scopeOf, useEditor, type Editor } from './editor'
import { docked } from './Popover'

export function Swatches({ editor }: { editor: Editor }) {
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const swatches = snapshot.swatches
  const mode = useEditor(editor, (e) => e.snapshot.colorMode)
  const [editing, setEditing] = useState<string | null>(null)
  const [renaming, setRenaming] = useState<string | null>(null)
  const [menu, setMenu] = useState<{ x: number; y: number; id: string } | null>(null)
  const list = useRef<HTMLDivElement>(null)
  const swatch = swatches.find((s) => s.id === editing)

  const add = () => {
    const node = editor.selected()[0]
    const fill = node?.fills.find((f) => f.type === 'solid')
    const color = node && fill ? resolve(fill.color, scopeOf(snapshot, node.activeModes)) : neutral('black', mode)
    const name = nextName('Swatch', swatches.map((s) => s.name))
    setEditing(editor.apply({ type: 'addSwatch', name, color, spot: false })[0] ?? null)
  }
  const remove = (id: string) => {
    editor.apply({ type: 'deleteSwatch', id })
    if (editing === id) setEditing(null)
  }
  const rename = (id: string) => {
    setEditing(null)
    setRenaming(id)
  }
  const duplicate = (id: string) => {
    const s = swatches.find((s) => s.id === id)!
    editor.apply({ type: 'addSwatch', name: nextName(s.name.replace(/ \d+$/, ''), swatches.map((s) => s.name)), color: s.color, spot: s.spot })
  }
  const set = (patch: { name?: string; color?: Color; spot?: boolean }) =>
    editing && editor.apply({ type: 'setSwatch', id: editing, ...patch })

  return (
    <Section
      title="Swatches"
      actions={
        <Button variant="icon" label="Add swatch" onClick={add} icon="plus" />
      }
    >
      <Listbox ref={list} label="Swatches" className="swatch-list" items={swatches.map((s) => s.id)} selected={(id) => id === editing}>
        {(option) => swatches.map((s) => (
          <div
            key={s.id}
            className="swatch-row"
            data-id={s.id}
            onDoubleClick={() => rename(s.id)}
            onContextMenu={(e) => {
              e.preventDefault()
              setMenu({ x: e.clientX, y: e.clientY, id: s.id })
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && renaming !== s.id) setEditing(s.id)
            }}
          >
            {renaming === s.id ? (
              <div className="swatch-option" onBlur={() => setRenaming(null)}>
                <Chip color={s.color} scope={NO_SCOPE} />
                <NameInput label="Swatch name" value={s.name} autoFocus onCommit={(name) => editor.apply({ type: 'setSwatch', id: s.id, name })} />
              </div>
            ) : (
              <SwatchOption swatch={s} mode={mode} option={option(s.id)} onPick={() => setEditing(s.id)} />
            )}
            {renaming !== s.id && (
              <Button
                variant="icon"
                className="swatch-delete"
                label={`Delete ${s.name}`}
                tip="Delete swatch"
                onClick={() => remove(s.id)}
                icon="minus"
              />
            )}
          </div>
        ))}
      </Listbox>
      {menu &&
        createPortal(
          <ContextMenu
            anchor={() => new DOMRect(menu.x, menu.y)}
            label="Swatch"
            onClose={() => setMenu(null)}
            items={[
              { label: 'Edit', run: () => setEditing(menu.id) },
              { label: 'Rename', run: () => rename(menu.id) },
              { label: 'Duplicate', run: () => duplicate(menu.id) },
              { label: 'Delete', run: () => remove(menu.id), danger: true },
            ]}
          />,
          document.body,
        )}
      {swatch &&
        createPortal(
          <Picker
            key={swatch.id}
            anchor={() => docked(list.current!.querySelector(`[data-id="${CSS.escape(swatch.id)}"]`) ?? list.current!)()}
            side="right"
            label="Edit swatch"
            color={swatch.color}
            mode={swatch.spot ? 'cmyk' : mode}
            scope={scopeOf(snapshot)}
            onChange={(color) => set({ color })}
            onClose={() => setEditing(null)}
          >
            <div className="grid">
              <label className="field wide">
                <span className="field-label">Name</span>
                <NameInput label="Name" value={swatch.name} onCommit={(name) => set({ name })} />
              </label>
              <Check
                label="Spot color"
                value={swatch.spot}
                set={(spot) => {
                  const c = swatch.color
                  set({ spot, color: spot && typeof c === 'number' ? fromRgb(rgb(c, scopeOf(snapshot)), c, 'cmyk') : c })
                }}
              />
            </div>
          </Picker>,
          document.body,
        )}
    </Section>
  )
}
