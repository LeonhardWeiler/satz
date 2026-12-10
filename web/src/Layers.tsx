import { useState, type DragEvent, type KeyboardEvent, type ReactNode } from 'react'
import { LINE, rove } from './controls'
import { useEditor, type Editor } from './editor'
import { enter } from './keys'
import { Icon, KindIcon } from './icons'
import type { Node } from './model'
import { span } from './select'
import { useSettings } from './settings'

type Drop = { id: string; at: 'above' | 'below' | 'into' }

const flows = (n: object) => ('direction' in n && n.direction !== 'none') || ('table' in n && !!n.table)
const inOrder = (nodes: Node[], flow: boolean) => (flow ? nodes : nodes.toReversed())

export function Layers({ editor }: { editor: Editor }) {
  const page = useEditor(editor, (e) => e.page)
  const selection = useEditor(editor, (e) => e.selection)
  const renaming = useEditor(editor, (e) => e.renaming)
  const all = useEditor(editor, (e) => e.snapshot.pages)
  const spread = useSettings().layers === 'spread'
  const looked = useEditor(editor, (e) => e.overview && (e.overview.length === 1 ? [...e.snapshot.pages, ...e.snapshot.masters].find((p) => p.id === e.overview![0]) : undefined))
  const pages = looked !== null ? (looked ? [looked] : []) : spread ? editor.spread : [page]
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(new Set())
  const [drop, setDrop] = useState<Drop | null>(null)
  const [dragging, setDragging] = useState<string[]>([])

  const toggle = (id: string) =>
    setCollapsed((c) => {
      const next = new Set(c)
      if (!next.delete(id)) next.add(id)
      return next
    })

  const select = (id: string, e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }) => {
    const range = e.shiftKey && span(pages.flatMap((p) => shown(p.children)).map((n) => n.id), selection, id)
    editor.set({
      selection: range || (e.ctrlKey || e.metaKey ? (selection.includes(id) ? selection.filter((s) => s !== id) : [...selection, id]) : [id]),
    })
  }

  const rename = (id: string, name: string | null) => {
    if (name) editor.apply({ type: 'set', id, name })
    editor.set({ renaming: null })
  }

  const shown = (nodes: Node[], flow = false): Node[] =>
    inOrder(nodes, flow).flatMap((n) => [n, ...('children' in n && !collapsed.has(n.id) ? shown(n.children, flows(n)) : [])])
  const stop = pages.flatMap((p) => shown(p.children)).find((n) => selection.includes(n.id))?.id ?? pages[0]?.children.at(-1)?.id

  const onKey = (e: KeyboardEvent<HTMLUListElement>) => {
    const items = [...e.currentTarget.querySelectorAll('.layer-name')]
    const item = (e.target as HTMLElement).closest<HTMLElement>('[role=treeitem]')
    if (rove(e, items, LINE)) {
      const to = document.activeElement?.closest<HTMLElement>('[role=treeitem]')
      if (e.shiftKey && to && to !== item) select(to.dataset.id!, e)
      return
    }
    if (!item || !items.includes(e.target as Element)) return
    const id = item.dataset.id!
    const open = item.getAttribute('aria-expanded')
    const focus = (el: Element | null | undefined) => (el as HTMLElement | null)?.focus()
    if (e.key === 'Enter' || e.key === 'F2') e.stopPropagation()
    if (e.key === 'F2') editor.set({ renaming: id })
    else if (e.key === 'Enter' && !selection.includes(id)) editor.set({ selection: [id] })
    else if (e.key === 'Enter') enter(editor, e.shiftKey)
    else if (e.key === 'ArrowRight' && open === 'false') toggle(item.dataset.id!)
    else if (e.key === 'ArrowRight' && open === 'true') focus(item.querySelector('[role=group] .layer-name'))
    else if (e.key === 'ArrowLeft' && open === 'true') toggle(item.dataset.id!)
    else if (e.key === 'ArrowLeft') focus(item.parentElement?.closest('[role=treeitem]')?.querySelector('.layer-name'))
    else return
    e.preventDefault()
  }

  const dragged = (id?: string): boolean => id !== undefined && (dragging.includes(id) || dragged(editor.nodes.get(id)?.parent?.id))

  const over = (e: DragEvent, node: Node) => {
    if (!dragging.length || dragged(node.id)) return
    e.preventDefault()
    const r = e.currentTarget.getBoundingClientRect()
    const f = (e.clientY - r.top) / r.height
    const container = node.kind === 'group' || node.kind === 'frame'
    const at = container && f > 0.25 && f < 0.75 ? 'into' : f < 0.5 ? 'above' : 'below'
    if (drop?.id !== node.id || drop.at !== at) setDrop({ id: node.id, at })
  }

  const onDrop = (e: DragEvent) => {
    e.preventDefault()
    if (!drop) return
    const { id, at } = drop
    const target = editor.nodes.get(id)!
    if (at === 'into' && 'children' in target.node) {
      editor.apply({ type: 'move', ids: dragging, parent: id, index: target.node.children.length })
    } else {
      const parent = target.parent ?? target.page ?? page
      const others = parent.children.filter((n) => !dragging.includes(n.id))
      const i = others.findIndex((n) => n.id === id)
      editor.apply({
        type: 'move',
        ids: dragging,
        parent: parent.id,
        index: (at === 'above') !== flows(parent) ? i + 1 : i,
      })
    }
    setDrop(null)
  }

  const rows = (nodes: Node[], level: number, flow = false): ReactNode =>
    inOrder(nodes, flow).map((node) => {
      const mask = nodes.slice(nodes.indexOf(node) + 1).find((n) => n.mask)
      const kids = 'children' in node && node.children.length > 0
      const open = kids && !collapsed.has(node.id)
      return (
        <li
          key={node.id}
          role="treeitem"
          data-id={node.id}
          aria-level={level}
          aria-selected={selection.includes(node.id)}
          aria-expanded={kids ? open : undefined}
        >
          <div
            className="layer"
            style={{ paddingLeft: 4 + (level - 1) * 16 }}
            data-hidden={node.hidden || undefined}
            data-locked={node.locked || undefined}
            onMouseEnter={() => editor.point({ hover: node.id })}
            data-dragging={dragging.includes(node.id) || undefined}
            data-drop={drop?.id === node.id ? drop.at : undefined}
            draggable={renaming !== node.id}
            onDragStart={(e) => {
              const ids = selection.includes(node.id) ? selection : [node.id]
              e.dataTransfer.effectAllowed = 'move'
              e.dataTransfer.setData('text/plain', ids.join(' '))
              setDragging(ids)
            }}
            onDragOver={(e) => over(e, node)}
            onDragLeave={() => setDrop(null)}
            onDrop={onDrop}
            onDragEnd={() => {
              setDragging([])
              setDrop(null)
            }}
          >
            {kids ? (
              <button
                type="button"
                className="chevron"
                tabIndex={-1}
                aria-label={open ? 'Collapse' : 'Expand'}
                data-open={open || undefined}
                onClick={() => toggle(node.id)}
              >
                <Icon name="chevron" />
              </button>
            ) : mask ? (
              <span className="chevron masked" title={`Masked by ${mask.name}`}>
                <Icon name="masked" />
              </span>
            ) : (
              <span className="chevron" />
            )}
            <KindIcon node={node} />
            {node.overrideOf && (
              <span className="kind override" title="Overrides a master layer">
                <Icon name="master" />
              </span>
            )}
            {renaming === node.id ? (
              <input
                className="rename"
                aria-label="Layer name"
                defaultValue={node.name}
                autoFocus
                onFocus={(e) => e.currentTarget.select()}
                onBlur={(e) => rename(node.id, e.currentTarget.value.trim())}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') e.currentTarget.blur()
                  if (e.key === 'Escape') rename(node.id, null)
                }}
              />
            ) : (
              <button
                type="button"
                className="layer-name"
                tabIndex={node.id === stop ? 0 : -1}
                onClick={(e) => select(node.id, e)}
                onContextMenu={() => selection.includes(node.id) || editor.set({ selection: [node.id] })}
                onDoubleClick={() => editor.set({ renaming: node.id })}
              >
                {node.name}
              </button>
            )}
            <span className="acts">
              <button
                type="button"
                className="icon-button"
                tabIndex={-1}
                data-on={node.locked || undefined}
                aria-label={node.locked ? 'Unlock' : 'Lock'}
                title={node.locked ? 'Unlock' : 'Lock'}
                data-action="Lock"
                onClick={() => editor.apply({ type: 'set', id: node.id, locked: !node.locked })}
              >
                <Icon name={node.locked ? 'lock' : 'unlock'} />
              </button>
              <button
                type="button"
                className="icon-button"
                tabIndex={-1}
                data-on={node.hidden || undefined}
                aria-label={node.hidden ? 'Show' : 'Hide'}
                title={node.hidden ? 'Show' : 'Hide'}
                data-action="Hide"
                onClick={() => editor.apply({ type: 'set', id: node.id, hidden: !node.hidden })}
              >
                <Icon name={node.hidden ? 'eyeOff' : 'eye'} />
              </button>
            </span>
          </div>
          {open && <ul role="group">{rows(node.children, level + 1, flows(node))}</ul>}
        </li>
      )
    })

  return (
    <nav className="panel layers" aria-label="Layers" inert={looked !== null}>
      {looked === null && pages.every((p) => !p.children.length) && <p className="empty layers-empty">No layers yet. Draw one with the toolbar.</p>}
      <ul
        role="tree"
        aria-label="Layers"
        aria-multiselectable="true"
        className="tree"
        onKeyDown={onKey}
        onMouseLeave={() => editor.point({ hover: null })}
      >
        {pages.length > 1
          ? pages.map((p) => (
              <li key={p.id} role="treeitem" aria-level={1} aria-expanded={!collapsed.has(p.id)}>
                <button type="button" className="layer layer-page" tabIndex={-1} onClick={() => toggle(p.id)}>
                  <span className="chevron" data-open={!collapsed.has(p.id) || undefined}>
                    <Icon name="chevron" />
                  </span>
                  Page {all.indexOf(p) + 1}
                </button>
                {!collapsed.has(p.id) && <ul role="group">{rows(p.children, 2)}</ul>}
              </li>
            ))
          : pages[0] && rows(pages[0].children, 1)}
      </ul>
    </nav>
  )
}
