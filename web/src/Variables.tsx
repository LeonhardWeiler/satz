import { isValidElement, useEffect, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { Chip, ColorPicker } from './ColorPicker'
import { ContextMenu } from './ContextMenu'
import { neutral } from './color'
import { Check, Field, FontSelect, Listbox, Menu, MenuItem, NameInput, nextName, Section, Select } from './controls'
import { scopeOf, useEditor, type Editor } from './editor'
import { Icon } from './icons'
import { BINDABLE, type Bindable as Prop, type Modes, type Typeface, type Value, type Variable } from './model'
import { docked, Popover } from './Popover'

type Kind = 'color' | 'number' | 'font' | 'boolean'
const KINDS: Record<Kind, string> = { color: 'Color', number: 'Number', font: 'Font', boolean: 'Boolean' }
const KIND_ICONS = { color: 'drop', number: 'hash', font: 'text', boolean: 'check' } as const
export function kindOf({ id, values }: Variable): Kind {
  const [v] = Object.values(values)
  if (!v) throw new Error(`variable ${id} has no value`)
  return 'color' in v ? 'color' : 'number' in v ? 'number' : 'boolean' in v ? 'boolean' : 'font'
}

export function Variables({ editor }: { editor: Editor }) {
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const [menu, setMenu] = useState<DOMRect | null>(null)
  const [open, setOpen] = useState<string | null>(null)
  const [renaming, setRenaming] = useState<string | null>(null)
  const [rowMenu, setRowMenu] = useState<{ x: number; y: number; id: string } | null>(null)
  const { collections, variables, colorMode } = snapshot
  const scope = { ...scopeOf(snapshot), variables: [] }
  const fonts = [...snapshot.fonts, ...snapshot.missingFonts.map((m) => m.font)]

  const add = (kind: Kind) =>
    editor.batch(() => {
      const collection = collections[0]?.id ?? editor.apply({ type: 'addCollection', name: 'Variables' })[0]
      if (!collection) return
      const value: Value = kind === 'color' ? { color: neutral('black', colorMode) } : kind === 'number' ? { number: 0 } : kind === 'boolean' ? { boolean: true } : { font: null }
      const name = nextName(KINDS[kind], variables.map((v) => v.name))
      setOpen(editor.apply({ type: 'addVariable', collection, name, value })[0] ?? null)
    })
  const remove = (id: string) => {
    editor.apply({ type: 'deleteVariable', id })
    if (open === id) setOpen(null)
  }
  const rename = (id: string) => {
    setOpen(null)
    setRenaming(id)
  }
  const duplicate = (id: string) =>
    editor.batch(() => {
      const v = variables.find((v) => v.id === id)
      const [mode, ...modes] = collections.find((c) => c.id === v?.collection)?.modes ?? []
      const value = mode && v?.values[mode.id]
      if (!v || !value) return
      const name = nextName(v.name.replace(/ \d+$/, ''), variables.map((v) => v.name))
      const [copy] = editor.apply({ type: 'addVariable', collection: v.collection, name, value })
      if (copy) for (const m of modes) editor.apply({ type: 'setVariable', id: copy, mode: m.id, value: v.values[m.id] })
    })
  const preview = (variable: Variable) => {
    const mode = collections.find((c) => c.id === variable.collection)?.modes[0]
    const v = mode && variable.values[mode.id]
    if (!v) return null
    return 'color' in v ? <Chip color={v.color} scope={scope} /> : 'number' in v ? <span>{v.number}</span> : 'boolean' in v ? <span>{v.boolean ? 'True' : 'False'}</span> : <span>{(v.font ?? fonts[0])?.name}</span>
  }

  return (
    <Section title="Variables" onAdd={(e) => setMenu(e.currentTarget.getBoundingClientRect())}>
      {variables.length > 0 && (
        <div className="var-group">
          {variables.map((v) => (
            <div
              key={v.id}
              className="swatch-row"
              data-variable={v.id}
              onDoubleClick={() => rename(v.id)}
              onContextMenu={(e) => {
                e.preventDefault()
                setRowMenu({ x: e.clientX, y: e.clientY, id: v.id })
              }}
            >
              {renaming === v.id ? (
                <div className="var" onBlur={() => setRenaming(null)}>
                  <Icon name={KIND_ICONS[kindOf(v)]} />
                  <NameInput label="Variable name" value={v.name} autoFocus onCommit={(name) => editor.apply({ type: 'setVariable', id: v.id, name })} />
                </div>
              ) : (
                <>
                  <button type="button" className="var" aria-haspopup="dialog" aria-expanded={open === v.id} onClick={() => setOpen(open === v.id ? null : v.id)}>
                    <Icon name={KIND_ICONS[kindOf(v)]} />
                    <span className="var-name">{v.name}</span>
                    <span className="var-value">{preview(v)}</span>
                  </button>
                  <button type="button" className="swatch-delete" aria-label={`Delete ${v.name}`} title="Delete variable" onClick={() => remove(v.id)}>
                    <Icon name="minus" />
                  </button>
                </>
              )}
            </div>
          ))}
        </div>
      )}
      {rowMenu &&
        createPortal(
          <ContextMenu
            anchor={() => new DOMRect(rowMenu.x, rowMenu.y)}
            label="Variable"
            onClose={() => setRowMenu(null)}
            items={[
              ['Edit', () => setOpen(rowMenu.id), true],
              ['Rename', () => rename(rowMenu.id), true],
              ['Duplicate', () => duplicate(rowMenu.id), true],
              ['Delete', () => remove(rowMenu.id), true],
            ]}
          />,
          document.body,
        )}
      {menu &&
        createPortal(
          <ContextMenu
            anchor={() => menu}
            side="bottom"
            label="Create variable"
            onClose={() => setMenu(null)}
            items={(Object.keys(KINDS) as Kind[]).map((k): [string, () => void, boolean] => [KINDS[k], () => add(k), true])}
          />,
          document.body,
        )}
      {open &&
        variables.some((v) => v.id === open) &&
        createPortal(<VariableEditor editor={editor} id={open} fonts={fonts} onClose={() => setOpen(null)} />, document.body)}
    </Section>
  )
}

function VariableEditor({ editor, id, fonts, onClose }: { editor: Editor; id: string; fonts: Typeface[]; onClose: () => void }) {
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const ref = useRef<HTMLDivElement>(null)
  const v = snapshot.variables.find((v) => v.id === id)!
  const c = snapshot.collections.find((c) => c.id === v.collection)!
  const scope = { ...scopeOf(snapshot), variables: [] }
  const row = () => document.querySelector(`[data-variable="${id}"]`)

  useEffect(() => ref.current?.focus(), [])
  useEffect(() => {
    const aside = (t: EventTarget | null) => t instanceof Element && !!t.closest('.picker:not(.var-editor), .menu-backdrop')
    const down = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node) && !row()?.contains(e.target as Node) && !aside(e.target)) onClose()
    }
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || aside(document.activeElement)) return
      e.preventDefault()
      e.stopPropagation()
      onClose()
    }
    document.addEventListener('pointerdown', down, true)
    document.addEventListener('keydown', key, true)
    return () => {
      document.removeEventListener('pointerdown', down, true)
      document.removeEventListener('keydown', key, true)
    }
  })

  return (
    <Popover
      ref={ref}
      anchor={() => { const r = row(); return r ? docked(r)() : new DOMRect() }}
      side="left"
      className="picker var-editor"
      role="dialog"
      aria-label={`Edit ${v.name}`}
      tabIndex={-1}
    >
      <header className="picker-header">
        <h2>Edit variable</h2>
      </header>
      <label className="field">
        <span className="field-label">Name</span>
        <NameInput label="Variable name" value={v.name} onCommit={(name) => editor.apply({ type: 'setVariable', id, name })} />
      </label>
      {c.modes.map((m) => {
        const value = v.values[m.id]
        if (!value) return null
        const label = `${v.name} in ${m.name}`
        const set = (value: Value) => editor.apply({ type: 'setVariable', id, mode: m.id, value })
        return (
          <div key={m.id} className="var-mode">
            <label className="field">
              <NameInput label="Mode name" value={m.name} onCommit={(name) => editor.apply({ type: 'setMode', collection: c.id, id: m.id, name })} />
            </label>
            {'color' in value ? (
              <ColorPicker label={label} color={value.color} mode={snapshot.colorMode} scope={scope} editor={editor} onChange={(color) => set({ color })} />
            ) : 'number' in value ? (
              <Field label="" title={label} unit="" min={-Infinity} value={value.number} onCommit={(number) => set({ number })} />
            ) : 'boolean' in value ? (
              <Check label={label} value={value.boolean} set={(boolean) => set({ boolean })} />
            ) : (
              <FontSelect label={label} faces={fonts} value={(value.font ?? fonts[0])?.hash ?? null} compact onChange={(font) => set({ font })} />
            )}
            {c.modes.length > 1 && (
              <button
                type="button"
                className="icon-button"
                aria-label={`Delete mode ${m.name}`}
                title={`Delete mode ${m.name}`}
                onClick={() => editor.apply({ type: 'deleteMode', collection: c.id, id: m.id })}
              >
                <Icon name="minus" />
              </button>
            )}
          </div>
        )
      })}
      <div className="row">
        <button
          type="button"
          className="button"
          onClick={() => editor.apply({ type: 'addMode', collection: c.id, name: nextName('Mode', c.modes.map((m) => m.name)) })}
        >
          <Icon name="plus" />
          Add mode
        </button>
      </div>
    </Popover>
  )
}

export function ModeSelects({ editor, id, own, inherited }: { editor: Editor; id: string; own: Modes; inherited: Modes }) {
  const collections = useEditor(editor, (e) => e.snapshot.collections)
  return collections
    .filter((c) => c.modes.length > 1)
    .map((c) => {
      const auto = c.modes.find((m) => m.id === inherited[c.id]) ?? c.modes[0]
      if (!auto) return null
      const many = collections.length > 1
      const options = Object.fromEntries([['', `Auto (${auto.name})`] as const, ...c.modes.map((m) => [m.id, m.name] as const)])
      return (
        <Select
          key={c.id}
          label={many ? `${c.name} mode` : 'Mode'}
          prefix={many ? `${c.name} mode` : 'Variable mode'}
          wide
          value={c.modes.find((m) => m.id === own[c.id])?.id ?? ''}
          options={options}
          onChange={(mode) => editor.apply({ type: 'useMode', id, collection: c.id, mode: mode || null })}
        />
      )
    })
}

export function Bindable({
  editor,
  id,
  prop,
  title,
  label,
  children,
}: {
  editor: Editor
  id: string
  prop: Prop
  title: string
  label: ReactNode
  children: ReactNode
}) {
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const field = isValidElement<{ unit?: string; value?: number | null }>(children) ? children.props : {}
  const unit = field.unit
  const create = () =>
    editor.batch(() => {
      const collection = snapshot.collections[0]?.id ?? editor.apply({ type: 'addCollection', name: 'Variables' })[0]
      if (!collection) return
      const number = (unit === '%' ? field.value! / 100 : field.value!) / ((BINDABLE as Record<string, number>)[prop] ?? 1)
      const [made] = editor.apply({ type: 'addVariable', collection, name: nextName(title, snapshot.variables.map((v) => v.name)), value: { number } })
      if (made) bind(made)
    })
  const [open, setOpen] = useState(false)
  const ref = useRef<HTMLDivElement>(null)
  const bound = (snapshot.textStyles.find((s) => s.id === id)?.bindings ?? editor.nodes.get(id)?.node.bindings)?.[prop]
  const variable = snapshot.variables.find((v) => v.id === bound)
  const kind = prop === 'font' ? 'font' : 'number'
  const numbers = snapshot.variables.filter((v) => kindOf(v) === kind)
  const creates = !numbers.length && kind === 'number' && typeof field.value === 'number'
  const anchor = () => ref.current!.getBoundingClientRect()
  const bind = (variable: string | null) => {
    setOpen(false)
    editor.apply({ type: 'bind', id, prop, variable })
  }

  return (
    <div
      ref={ref}
      className="bindable"
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false)
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape' && open) {
          e.stopPropagation()
          setOpen(false)
        }
      }}
    >
      {variable ? (
        <div className="field">
          {label && <span className="field-label">{label}</span>}
          <button
            type="button"
            className="pill"
            aria-label={`${title}: ${variable.name}`}
            title={`${title}: ${variable.name}`}
            aria-haspopup={creates ? 'menu' : 'listbox'}
            aria-expanded={open}
            onClick={() => setOpen((o) => !o)}
          >
            <Icon name={KIND_ICONS[kind]} size={12} />
            {variable.name}
          </button>
          <button
            type="button"
            className="icon-button"
            aria-label={`Detach variable from ${title}`}
            title="Detach variable"
            onClick={() => bind(null)}
          >
            <Icon name="detach" />
          </button>
        </div>
      ) : (
        <>
          {children}
          <button
            type="button"
            className="icon-button bind-button"
            aria-label={`Apply variable to ${title}`}
            title="Apply variable"
            aria-haspopup={creates ? 'menu' : 'listbox'}
            aria-expanded={open}
            onClick={() => setOpen((o) => !o)}
          >
            <Icon name="variable" />
          </button>
        </>
      )}
      {open &&
        (creates ? (
          <Menu anchor={anchor} side="left" className="plain" label={`${KINDS[kind]} variables`}>
            <MenuItem onClick={create}>
              <span>Create from value</span>
            </MenuItem>
          </Menu>
        ) : (
          <Listbox
            anchor={anchor}
            className={numbers.length ? 'menu' : 'menu plain'}
            label={`${KINDS[kind]} variables`}
            items={numbers}
            selected={(v) => v.id === bound}
            empty={<p className="menu-empty">No {kind} variables yet. Add them under Variables.</p>}
          >
            {(option) =>
              numbers.map((v) => (
                <button key={v.id} type="button" {...option(v)} className="menu-item" onClick={() => bind(v.id)}>
                  <span>{v.id === bound && <Icon name="check" />}</span>
                  <span>{v.name}</span>
                </button>
              ))
            }
          </Listbox>
        ))}
    </div>
  )
}
