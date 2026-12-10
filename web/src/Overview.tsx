import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent, type ReactNode } from 'react'
import type { CanvasKit, GrDirectContext, Surface } from 'canvaskit-wasm'
import { createPortal } from 'react-dom'
import { addPage } from './commands'
import { ContextMenu } from './ContextMenu'
import { Field, Listbox, type Option } from './controls'
import { prefix } from './engine/engine'
import { firstPage, useEditor, type Editor } from './editor'
import { Icon } from './icons'
import { pageName, type Page, type Snapshot } from './model'
import { Renderer, type Sheet } from './renderer'
import { edgeScroll } from './scroll'
import { span } from './select'
import { setSettings, settings, useSettings } from './settings'

type Lists = { id: string; x: number }[]
type Menu = { id: string; master: boolean; x: number; y: number }

const ZOOM: [number, number] = [80, 480]
const clamp = (v: number, [lo, hi]: [number, number]) => Math.round(Math.min(hi, Math.max(lo, v)))
const resize = (patch: Partial<typeof settings.overview>) => setSettings({ overview: { ...settings.overview, ...patch } })

let painter: ReturnType<typeof makePainter> | undefined

function makePainter(ck: CanvasKit, editor: Editor) {
  let renderer: Renderer | undefined
  let gpu: GrDirectContext | null = null
  let surface: Surface | null = null
  const off = new OffscreenCanvas(1, 1)
  const queue = new Map<HTMLCanvasElement, [Lists, Sheet[], Snapshot]>()
  const waiting = new Map<HTMLCanvasElement, [Lists, Sheet[], Snapshot]>()
  const pictures = new Map<string, { bitmap: ImageBitmap; of: string }>()
  const used = new Set<string>()
  const show = (c: HTMLCanvasElement, picture?: ImageBitmap) => {
    if (!picture) return
    ;[c.width, c.height] = [Math.round(c.clientWidth * devicePixelRatio), Math.round(c.clientHeight * devicePixelRatio)]
    c.getContext('2d')!.drawImage(picture, 0, 0, c.width, c.height)
  }
  let frame = 0
  const draw = (c: HTMLCanvasElement, lists: Lists, sheets: Sheet[], snapshot: Snapshot) => {
    if (!c.isConnected) return
    const width = Math.round(c.clientWidth * devicePixelRatio)
    const height = Math.round(c.clientHeight * devicePixelRatio)
    const { colorMode, profile } = snapshot
    const key = JSON.stringify([lists, sheets])
    const of = JSON.stringify([width, height, colorMode, profile, lists.map((l) => editor.engine.listVersion(l.id))])
    if (pictures.get(key)?.of === of) return show(c, pictures.get(key)!.bitmap)
    const left = Math.min(...sheets.map((s) => s.x))
    const zoom = width / (Math.max(...sheets.map((s) => s.x + s.width)) - left)
    if (off.width !== width || off.height !== height || !surface) {
      ;[off.width, off.height] = [width, height]
      gpu ??= ck.MakeWebGLContext(ck.GetWebGLContext(off))
      surface?.delete()
      surface = gpu && ck.MakeOnScreenGLSurface(gpu, width, height, ck.ColorSpace.SRGB)
      if (!surface) return
    }
    renderer ??= new Renderer(ck, editor.engine, () => {
      for (const [c, args] of waiting) if (c.isConnected) queue.set(c, args)
      frame ||= requestAnimationFrame(run)
    }, 1024)
    renderer.reprofile(profile ?? '')
    renderer.draw(surface.getCanvas(), lists, sheets, { x: -left * zoom, y: 0, zoom }, 1, null, colorMode === 'cmyk')
    surface.flush()
    if (renderer.decoding) waiting.set(c, [lists, sheets, snapshot])
    else waiting.delete(c)
    pictures.get(key)?.bitmap.close()
    pictures.set(key, { bitmap: off.transferToImageBitmap(), of: renderer.decoding ? '' : of })
    show(c, pictures.get(key)!.bitmap)
  }
  const run = () => {
    const end = performance.now() + 8
    for (const [c, [lists, sheets, snapshot]] of queue) {
      if (performance.now() > end) break
      queue.delete(c)
      draw(c, lists, sheets, snapshot)
    }
    frame = queue.size ? requestAnimationFrame(run) : 0
  }
  return {
    paint: (c: HTMLCanvasElement, lists: Lists, sheets: Sheet[], snapshot: Snapshot) => {
      const key = JSON.stringify([lists, sheets])
      used.add(key)
      show(c, pictures.get(key)?.bitmap)
      queue.set(c, [lists, sheets, snapshot])
      frame ||= requestAnimationFrame(run)
    },
    stop: () => {
      cancelAnimationFrame(frame)
      frame = 0
      queue.clear()
      waiting.clear()
      for (const [key, { bitmap }] of pictures) {
        if (used.has(key)) continue
        bitmap.close()
        pictures.delete(key)
      }
      used.clear()
      renderer?.sweep()
    },
  }
}

function usePaint(ck: CanvasKit, editor: Editor) {
  const [p] = useState(() => (painter ??= makePainter(ck, editor)))
  useEffect(() => p.stop, [p])
  return p.paint
}

function Thumb({ paint, snapshot, lists, sheets, height }: { paint: ReturnType<typeof usePaint>; snapshot: Snapshot; lists: Lists; sheets: Sheet[]; height: number }) {
  const ref = useRef<HTMLCanvasElement>(null)
  const w = Math.max(...sheets.map((s) => s.x + s.width)) - Math.min(...sheets.map((s) => s.x))
  const h = Math.max(...sheets.map((s) => s.height))
  const key = JSON.stringify([lists, sheets, height])
  useEffect(() => {
    const [l, s] = JSON.parse(key) as [Lists, Sheet[]]
    paint(ref.current!, l, s, snapshot)
  }, [paint, snapshot, key])
  return <canvas ref={ref} className="thumb" style={{ width: Math.round((height * w) / h), height }} />
}

function ghost(data: DataTransfer, grabbed: HTMLElement, ids: string[]) {
  const deck = document.createElement('div')
  deck.className = 'ov-ghost'
  const cards = [...ids.filter((id) => `ov-${id}` !== grabbed.id).slice(0, 4).reverse().map((id) => document.getElementById(`ov-${id}`)), grabbed]
  const h = Math.min(grabbed.clientHeight, 160)
  cards.forEach((card, i) => {
    const src = card?.querySelector('canvas')
    if (!src) return
    const c = document.createElement('canvas')
    ;[c.width, c.height] = [src.width, src.height]
    c.getContext('2d')!.drawImage(src, 0, 0)
    const at = (cards.length - 1 - i) * 8
    Object.assign(c.style, { left: `${at}px`, top: `${at}px`, width: `${(h * src.width) / src.height}px`, height: `${h}px` })
    deck.append(c)
  })
  const count = document.createElement('b')
  count.textContent = String(ids.length)
  deck.append(count)
  document.body.append(deck)
  data.setDragImage(deck, 16, 16)
  setTimeout(() => deck.remove())
}

const sheet = (p: Page, x = 0): Sheet => ({ x, width: p.width, height: p.height, bleed: p.bleed })

export function Overview({ ck, editor }: { ck: CanvasKit; editor: Editor }) {
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const selected = useEditor(editor, (e) => e.overview) ?? []
  const current = useEditor(editor, (e) => e.pageId)
  const paint = usePaint(ck, editor)
  const list = useRef<HTMLDivElement>(null)
  const masterList = useRef<HTMLDivElement>(null)
  const [menu, setMenu] = useState<Menu | null>(null)
  const [renaming, setRenaming] = useState<string | null>(null)
  const [dragging, setDragging] = useState<string[] | null>(null)
  const [drop, setDrop] = useState<{ id: string; before: boolean } | null>(null)
  const [band, setBand] = useState<DOMRect | null>(null)
  const { pages, masters, spreads, facingPages: facing } = snapshot
  const ids = pages.map((p) => p.id)
  const masterIds = masters.map((m) => m.id)
  const listOf = (id: string) => (masterIds.includes(id) ? masterIds : ids)
  const { masters: wide, pages: PAGE, columns } = useSettings().overview
  const width = (p: Page) => Math.round((PAGE * p.width) / p.height)
  const grab = useRef(0)
  const scroller = useRef<HTMLDivElement>(null)

  useEffect(() => list.current?.focus(), [])
  useEffect(() => {
    const el = scroller.current!
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return
      e.preventDefault()
      resize({ pages: clamp(settings.overview.pages * Math.exp(-e.deltaY / 300), ZOOM) })
    }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  }, [])

  const select = (sel: string[]) => editor.set({ overview: sel })
  const close = () => editor.set({ overview: null })
  const openPage = (id: string) => {
    editor.showPage(id)
    close()
  }
  const click = (e: MouseEvent, id: string) => {
    const all = listOf(id)
    if (!e.ctrlKey && !e.metaKey && !e.shiftKey) return openPage(id)
    ;(all === ids ? list : masterList).current?.focus()
    const mine = selected.filter((s) => all.includes(s))
    const range = e.shiftKey && span(all, mine, id)
    if (range) return select(range)
    select(mine.includes(id) ? mine.filter((s) => s !== id) : [...mine, id])
  }
  const marquee = (e: PointerEvent<HTMLElement>, all: string[], box: HTMLElement | null) => {
    if (e.button !== 0 || (e.target as Element).closest('.ov-item, button, input, .ov-head')) return
    e.preventDefault()
    box?.focus()
    const el = e.currentTarget
    el.setPointerCapture(e.pointerId)
    const pane = box!.closest<HTMLElement>('.ov-col')!
    const start = { x: e.clientX + pane.scrollLeft, y: e.clientY + pane.scrollTop }
    let at = { clientX: e.clientX, clientY: e.clientY }
    const base = e.ctrlKey || e.metaKey || e.shiftKey ? selected.filter((id) => all.includes(id)) : []
    select(base)
    const update = () => {
      const [x, y] = [start.x - pane.scrollLeft, start.y - pane.scrollTop]
      const r = new DOMRect(Math.min(x, at.clientX), Math.min(y, at.clientY), Math.abs(at.clientX - x), Math.abs(at.clientY - y))
      const p = pane.getBoundingClientRect()
      const [left, top] = [Math.max(r.left, p.left), Math.max(r.top, p.top)]
      setBand(new DOMRect(left, top, Math.max(0, Math.min(r.right, p.right) - left), Math.max(0, Math.min(r.bottom, p.bottom) - top)))
      const hit = all.filter((id) => {
        const o = document.getElementById(`ov-${id}`)!.getBoundingClientRect()
        return o.left < r.right && r.left < o.right && o.top < r.bottom && r.top < o.bottom
      })
      select([...base.filter((id) => !hit.includes(id)), ...hit])
    }
    const edge = edgeScroll(
      () => pane.getBoundingClientRect(),
      (dx, dy) => {
        pane.scrollBy(dx, dy)
        update()
      },
    )
    const moved = (m: globalThis.PointerEvent) => {
      at = m
      edge.move(m)
      update()
    }
    const up = () => {
      el.removeEventListener('pointermove', moved)
      el.removeEventListener('pointerup', up)
      el.removeEventListener('pointercancel', up)
      edge.stop()
      setBand(null)
    }
    el.addEventListener('pointermove', moved)
    el.addEventListener('pointerup', up)
    el.addEventListener('pointercancel', up)
  }
  const move = (moving: string[], index: number) => editor.apply({ type: 'movePages', ids: moving, index })
  const show = (id?: string) => {
    if (!id) return
    editor.showPage(id)
    select([id])
  }
  const addMaster = (like: string, layers = false) => {
    const [id] = editor.apply({ type: 'addMaster', like, layers })
    if (id) openPage(id)
  }
  const deleteMasters = (del: string[]) => editor.batch(() => del.forEach((id) => editor.apply({ type: 'deleteMaster', id })))
  const rename = (id: string, name: string | null) => {
    if (name) editor.apply({ type: 'setMaster', id, name })
    setRenaming(null)
  }
  const openMenu = (e: MouseEvent, id: string, master: boolean) => {
    e.preventDefault()
    if (!selected.includes(id)) select([id])
    setMenu({ id, master, x: e.clientX, y: e.clientY })
  }

  const onKey = (e: KeyboardEvent, all: string[]) => {
    const mine = selected.filter((id) => all.includes(id))
    const i = Math.max(0, all.indexOf(mine.at(-1) ?? current))
    const d = e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : 0
    if (d && e.altKey) {
      if (mine.length === 1 && all[i + d]) move(mine, i + d)
    } else if (d) {
      const to = all[Math.max(0, Math.min(all.length - 1, i + d))]
      if (to) select(e.shiftKey ? [...mine.filter((id) => id !== to), to] : [to])
    } else if (e.key === 'Delete' || e.key === 'Backspace') {
      if (all === ids) editor.deletePages(mine.length ? mine : all.slice(i, i + 1))
      else if (mine.length) deleteMasters(mine)
    } else if (e.key === 'Enter' && all[i]) openPage(all[i])
    else if (e.key === 'F2' && all === masterIds && all[i]) setRenaming(all[i])
    else return
    e.preventDefault()
  }

  const activeIn = (list: string[]) => (selected.some((id) => list.includes(id)) ? `ov-${selected.at(-1)}` : null)

  const thumb = (id: string, label: string, title: string, vertical: boolean, picture: ReactNode, option: Option) => (
    <div
      key={id}
      id={`ov-${id}`}
      {...option}
      className={vertical ? 'ov-master' : 'ov-page'}
      aria-current={id === current ? 'page' : undefined}
      aria-label={label}
      title={title}
      data-drop={drop?.id === id ? (drop.before ? 'before' : 'after') : undefined}
      data-dragging={(dragging?.includes(id) && selected.includes(id)) || undefined}
      draggable
      onClick={(e) => click(e, id)}
      onContextMenu={(e) => openMenu(e, id, vertical)}
      onDragStart={(e) => {
        if (!selected.includes(id)) select([id])
        else if (selected.length > 1) ghost(e.dataTransfer, e.currentTarget, selected)
        e.dataTransfer.effectAllowed = 'move'
        e.dataTransfer.setData('text/plain', id)
        setDragging(listOf(id))
      }}
      onDragOver={(e) => {
        if (!dragging?.includes(id)) return
        e.preventDefault()
        const r = e.currentTarget.getBoundingClientRect()
        const before = vertical ? e.clientY < r.top + r.height / 2 : e.clientX < r.left + r.width / 2
        if (drop?.id !== id || drop.before !== before) setDrop({ id, before })
      }}
      onDragLeave={() => setDrop(null)}
      onDrop={(e) => {
        e.preventDefault()
        if (dragging && drop && !selected.includes(drop.id)) {
          const others = dragging.filter((o) => !selected.includes(o))
          move(
            dragging.filter((o) => selected.includes(o)),
            others.indexOf(drop.id) + (drop.before ? 0 : 1),
          )
        }
        setDrop(null)
      }}
      onDragEnd={() => {
        setDragging(null)
        setDrop(null)
      }}
    >
      {picture}
    </div>
  )

  const pageThumb = (p: Page, option: Option) => {
    const master = masters.find((m) => m.id === p.master)
    const name = pageName(snapshot, p.id)!
    return thumb(
      p.id,
      name,
      `${name}${master ? `, master ${master.name}` : ''}`,
      false,
      <Thumb paint={paint} snapshot={snapshot} lists={[{ id: p.id, x: 0 }]} sheets={[sheet(p)]} height={PAGE} />,
      option,
    )
  }

  const rows = facing ? spreads.map((s) => pages.filter((p) => s.includes(p.id))) : pages.map((p) => [p])
  const lead = width(firstPage(snapshot))
  return (
    <section className="overview" aria-label="Page overview" style={{ gridTemplateColumns: `${wide}px 1fr` }} onPointerDown={editor.gesture}>
      <div className="ov-col" onPointerDown={(e) => marquee(e, masterIds, masterList.current)}>
        <header className="ov-head">
          <h2>Masters</h2>
          <button type="button" className="icon-button" aria-label="New master" title="New master" onClick={() => addMaster(selected.at(-1) ?? current)}>
            <Icon name="plus" />
          </button>
        </header>
        <Listbox
          ref={masterList}
          className="ov-row"
          label="Masters"
          items={masterIds}
          selected={(id) => selected.includes(id)}
          active={activeIn(masterIds)}
          aria-multiselectable
          tabIndex={0}
          onKeyDown={(e) => e.target === e.currentTarget && onKey(e, masterIds)}
        >
          {(option) => masters.map((m) => (
            <div key={m.id} className="ov-item" data-current={m.id === current || undefined}>
              {thumb(
                m.id,
                m.name,
                `${m.name}, click to edit`,
                true,
                <Thumb
                  paint={paint}
                  snapshot={snapshot}
                  lists={[{ id: m.id, x: 0 }]}
                  sheets={facing ? [sheet(m, -m.width), sheet(m)] : [sheet(m)]}
                  height={Math.max(40, Math.round(((wide - 57) * m.height) / (m.width * (facing ? 2 : 1))))}
                />,
                option(m.id),
              )}
              {renaming === m.id ? (
                <input
                  className="rename"
                  aria-label="Master name"
                  defaultValue={m.name}
                  autoFocus
                  onFocus={(e) => e.currentTarget.select()}
                  onBlur={(e) => rename(m.id, e.currentTarget.value.trim())}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') e.currentTarget.blur()
                    if (e.key === 'Escape') rename(m.id, null)
                    e.stopPropagation()
                  }}
                />
              ) : (
                <span className="ov-cap" title={m.name} onDoubleClick={() => setRenaming(m.id)}>
                  <span>{m.name}</span>
                </span>
              )}
            </div>
          ))}
        </Listbox>
      </div>
      <div ref={scroller} className="ov-main" onPointerDown={(e) => marquee(e, ids, list.current)}>
        <header className="ov-head">
          <h2>Pages</h2>
          <Field label="Columns" unit="" int min={0} max={12} zero="Auto" value={columns} onCommit={(v) => resize({ columns: v })} />
          <button type="button" className="icon-button" aria-label="Add page" title="Add page" data-action="Add page" onClick={() => addPage(editor)}>
            <Icon name="plus" />
          </button>
        </header>
        <div className="ov-col">
          <Listbox
            ref={list}
            style={columns ? { display: 'grid', gridTemplateColumns: `repeat(${columns}, max-content)` } : undefined}
            className="ov-spreads"
            label="Pages"
            items={ids}
            selected={(id) => selected.includes(id)}
            active={activeIn(ids)}
            aria-multiselectable
            tabIndex={0}
            onKeyDown={(e) => onKey(e, ids)}
          >
            {(option) => rows.map((spread, k) => (
              <div
                key={spread.map((p) => p.id).join()}
                className="ov-item"
                role={facing ? 'group' : undefined}
                aria-label={facing ? `Spread ${spread.map((p) => snapshot.labels[ids.indexOf(p.id)]).join('–')}` : undefined}
                data-current={spread.some((p) => p.id === current) || undefined}
              >
                <div className="ov-pages" style={facing && k === 0 && spread.length === 1 ? { marginLeft: lead } : undefined}>
                  {spread.map((p) => pageThumb(p, option(p.id)))}
                </div>
                <span className="ov-cap" style={{ display: 'grid', gridTemplateColumns: spread.map((p) => `${width(p)}px`).join(' '), paddingLeft: facing && k === 0 && spread.length === 1 ? lead : 0 }}>
                  {spread.map((p) => {
                    const m = masters.find((m) => m.id === p.master)
                    return (
                      <span key={p.id}>
                        {snapshot.labels[ids.indexOf(p.id)]}
                        {m && (
                          <>
                            {' · '}
                            <b title={`Master ${m.name}`}>{prefix(m.name)}</b>
                          </>
                        )}
                      </span>
                    )
                  })}
                </span>
              </div>
            ))}
          </Listbox>
        </div>
      </div>
      <div
        className="ov-split"
        role="separator"
        aria-orientation="vertical"
        aria-label="Masters width"
        aria-valuenow={wide}
        style={{ left: wide - 3 }}
        onPointerDown={(e) => {
          grab.current = e.clientX - wide
          e.currentTarget.setPointerCapture(e.pointerId)
          e.preventDefault()
        }}
        onPointerMove={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId)) resize({ masters: clamp(e.clientX - grab.current, [120, 600]) })
        }}
        onDoubleClick={() => resize({ masters: 170 })}
      />
      {band && <div className="ov-band" style={{ left: band.x, top: band.y, width: band.width, height: band.height }} />}
      {menu &&
        createPortal(
          <ContextMenu
            anchor={() => new DOMRect(menu.x, menu.y)}
            label={menu.master ? 'Master' : 'Page'}
            onClose={() => setMenu(null)}
            items={
              menu.master
                ? [
                    ['Rename master', () => setRenaming(menu.id), true],
                    ['Duplicate master', () => addMaster(menu.id, true), true],
                    ['Delete master', () => deleteMasters(selected), true],
                  ]
                : [
                    ['Insert page', () => show(editor.apply({ type: 'addPage', after: menu.id })[0]), true],
                    ['Duplicate page', () => show(editor.apply({ type: 'duplicatePage', id: menu.id })[0]), true],
                    ['Create master from page', () => addMaster(menu.id, true), true],
                    null,
                    ...[null, ...masters].map((m): [string, () => void, boolean, boolean] => [
                      m ? `Master ${m.name}` : 'No master',
                      () => editor.batch(() => selected.forEach((page) => editor.apply({ type: 'useMaster', page, master: m?.id ?? null }))),
                      true,
                      pages.find((p) => p.id === menu.id)?.master === (m?.id ?? null),
                    ]),
                    null,
                    ['Delete page', () => editor.deletePages(selected), selected.length < pages.length],
                  ]
            }
          />,
          document.body,
        )}
    </section>
  )
}
