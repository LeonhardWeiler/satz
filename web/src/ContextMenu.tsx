import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { able, type Action } from './commands'
import { Button, Keys, Menu, MenuItem } from './controls'
import type { Editor } from './editor'
import { Icon, type IconName } from './icons'
import { keysOf } from './keys'
import { type Anchor } from './Popover'
import './ContextMenu.css'

export type Item = {
  label: string
  run: () => void
  disabled?: boolean | undefined
  checked?: boolean | undefined
  keys?: string | undefined
  danger?: boolean | undefined
  glyph?: string | undefined
  icon?: IconName | undefined
  figure?: ReactNode
  look?: CSSProperties | undefined
  remove?: { label: string; run: () => void } | undefined
}

export const actionItem = (editor: Editor, a: Action, label = a.title): Item => ({ label, run: () => a.run(editor), disabled: !able(editor, a), keys: keysOf(a), danger: a.danger })

export function ContextMenu({ id, anchor, side = 'right', label, items, search, onClose }: { id?: string; anchor: Anchor; side?: 'right' | 'bottom'; label: string; items: (Item | null)[]; search?: boolean | undefined; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null)
  const [query, setQuery] = useState('')
  const q = query.trim().toLowerCase()
  const radio = items.some((it) => it?.checked !== undefined)
  const group = items.indexOf(null)
  const first = Math.max(
    0,
    items.slice(0, group < 0 ? undefined : group).findIndex((it) => it?.checked),
  )
  const shown = q ? items.filter((it) => it?.label.toLowerCase().includes(q)) : items
  const [back] = useState(() => document.activeElement as HTMLElement | null)
  useEffect(() => {
    if (!ref.current!.contains(document.activeElement)) ref.current!.focus()
    return () => {
      if (document.activeElement === document.body) back?.focus({ preventScroll: true })
    }
  }, [back])
  return (
    <div className="menu-backdrop" onContextMenu={(e) => e.preventDefault()}>
      <Menu id={id} anchor={anchor} side={side} ref={ref} tabIndex={-1} className={radio ? undefined : 'plain'} style={side === 'bottom' ? { minWidth: anchor().width } : undefined} label={label} onClose={onClose}>
        {search && (
          <input
            className="menu-search"
            aria-label={`Search ${label}`}
            placeholder="Search"
            spellCheck={false}
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key !== 'Enter') return
              e.preventDefault()
              e.currentTarget.parentElement!.querySelector<HTMLElement>('[role^=menuitem]:not(:disabled)')?.click()
            }}
          />
        )}
        {shown.map((item, i) => {
          if (!item) return <hr key={i} className="menu-sep" />
          const { label, run, disabled, checked, keys, danger, glyph, icon, figure, look, remove } = item
          const row = (
            <MenuItem
              key={i}
              checked={checked}
              aria-haspopup={keys === '›' ? 'menu' : undefined}
              danger={danger}
              disabled={disabled}
              autoFocus={!search && i === first}
              onClick={() => {
                onClose()
                run()
              }}
            >
              {radio && <span>{checked && <Icon name="check" />}</span>}
              <span className={icon ? 'menu-action' : undefined} data-glyph={glyph} style={look}>
                {icon && <Icon name={icon} />}
                {figure}
                {label}
              </span>
              {keys === '›' ? <Icon name="chevron" /> : keys && <Keys keys={keys} />}
            </MenuItem>
          )
          return remove ? (
            <div key={i} className="menu-row">
              {row}
              <Button variant="icon" danger tabIndex={-1} label={remove.label} onClick={remove.run} icon="trash" />
            </div>
          ) : (
            row
          )
        })}
      </Menu>
    </div>
  )
}
