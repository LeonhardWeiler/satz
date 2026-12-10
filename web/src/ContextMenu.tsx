import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Keys, Menu, MenuItem } from './controls'
import { Icon } from './icons'
import { type Anchor } from './Popover'

export function ContextMenu({
  anchor,
  side = 'right',
  label,
  items,
  search,
  onClose,
}: {
  anchor: Anchor
  side?: 'right' | 'bottom'
  label: string
  items: ([ReactNode, () => void, boolean, boolean?, string?] | null)[]
  search?: boolean
  onClose: () => void
}) {
  const ref = useRef<HTMLDivElement>(null)
  const [query, setQuery] = useState('')
  const q = query.trim().toLowerCase()
  const radio = items.some((it) => it?.[3] !== undefined)
  const group = items.indexOf(null)
  const first = Math.max(0, items.slice(0, group < 0 ? undefined : group).findIndex((it) => it?.[3]))
  const shown = q ? items.filter((it) => it && String(it[0]).toLowerCase().includes(q)) : items
  const [back] = useState(() => document.activeElement as HTMLElement | null)
  useEffect(() => {
    if (!ref.current!.contains(document.activeElement)) ref.current!.focus()
    return () => {
      if (document.activeElement === document.body) back?.focus({ preventScroll: true })
    }
  }, [back])
  return (
    <div className="menu-backdrop" onPointerDown={onClose} onContextMenu={(e) => e.preventDefault()}>
      <Menu
        anchor={anchor}
        side={side}
        ref={ref}
        tabIndex={-1}
        className={radio ? undefined : 'plain'}
        style={side === 'bottom' ? { minWidth: anchor().width } : undefined}
        label={label}
        onPointerDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key !== 'Escape') return
          e.preventDefault()
          e.stopPropagation()
          onClose()
        }}
      >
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
          const [label, run, enabled, checked, keys] = item
          return (
            <MenuItem
              key={i}
              checked={checked}
              aria-haspopup={keys === '›' ? 'menu' : undefined}
              className={String(label).startsWith('Delete') ? 'danger' : undefined}
              disabled={!enabled}
              autoFocus={!search && i === first}
              onClick={() => {
                onClose()
                run()
              }}
            >
              {radio && <span>{checked && <Icon name="check" />}</span>}
              <span>{label}</span>
              {keys === '›' ? <Icon name="chevron" /> : keys && <Keys keys={keys} />}
            </MenuItem>
          )
        })}
      </Menu>
    </div>
  )
}
