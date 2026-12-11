import { useLayoutEffect, useRef, type FocusEvent, type HTMLAttributes, type KeyboardEvent as ReactKeyboardEvent, type ReactNode, type RefObject } from 'react'
import { createPortal } from 'react-dom'

export type Anchor = () => DOMRect

const GAP = 8
const MARGIN = 8

function flip(lo: number, hi: number, size: number, room: number, after: boolean) {
  const before = lo - GAP - size
  const fitsBefore = before >= MARGIN
  const fitsAfter = hi + GAP + size <= room - MARGIN
  return (after ? !fitsAfter && fitsBefore : fitsBefore || !fitsAfter) ? before : hi + GAP
}

const shift = (v: number, size: number, room: number) => Math.max(MARGIN, Math.min(v, room - MARGIN - size))

type Owner = () => Element | null | undefined
type Layer = { el: HTMLElement; owner: Owner; close: (refocus: boolean) => void }
const layers: Layer[] = []

const down = (e: PointerEvent) => {
  const t = e.target as Element
  for (const l of layers.toReversed()) {
    if (l.el instanceof HTMLDialogElement || l.el.contains(t) || l.owner()?.contains(t)) return
    l.close(false)
    if (t === l.el.parentElement && t.matches('.menu-backdrop')) return
  }
}

const escape = (e: KeyboardEvent) => {
  const top = layers.at(-1)!
  if (e.key !== 'Escape' || e.defaultPrevented || (e.target as Element).closest('dialog')?.contains(top.el) === false) return
  e.preventDefault()
  e.stopPropagation()
  top.close(true)
}

function useLayer(ref: RefObject<HTMLElement | null>, close?: (refocus: boolean) => void, owner?: Owner) {
  const latest = useRef({ close, owner })
  useLayoutEffect(() => {
    latest.current = { close, owner }
  })
  const on = !!close
  useLayoutEffect(() => {
    if (!on) return
    const layer = { el: ref.current!, owner: () => latest.current.owner?.(), close: (refocus: boolean) => latest.current.close?.(refocus) }
    if (!layers.length) {
      document.addEventListener('pointerdown', down, true)
      document.addEventListener('keydown', escape)
    }
    layers.push(layer)
    return () => {
      layers.splice(layers.indexOf(layer), 1)
      if (layers.length) return
      document.removeEventListener('pointerdown', down, true)
      document.removeEventListener('keydown', escape)
    }
  }, [on, ref])
}

export function Popover({
  anchor,
  side,
  ref: outer,
  onClose,
  owner,
  ...props
}: {
  anchor: Anchor
  side: 'left' | 'right' | 'top' | 'bottom'
  ref?: RefObject<HTMLDivElement | null>
  onClose?: (refocus: boolean) => void
  owner?: Owner
} & Omit<HTMLAttributes<HTMLDivElement>, 'onClose'>) {
  const own = useRef<HTMLDivElement>(null)
  const ref = outer ?? own
  useLayer(ref, onClose, owner)
  const latest = useRef(anchor)
  useLayoutEffect(() => {
    latest.current = anchor
  })
  useLayoutEffect(() => {
    const el = ref.current!
    const place = () => {
      const a = latest.current()
      const { offsetWidth: w, offsetHeight: h } = el
      const [vw, vh] = [window.innerWidth, window.innerHeight]
      const [x, y] =
        side === 'top' || side === 'bottom' ? [a.left + w <= vw - MARGIN ? a.left : a.right - w, flip(a.top, a.bottom, h, vh, side === 'bottom')] : [flip(a.left, a.right, w, vw, side === 'right'), a.top]
      el.style.left = `${shift(x, w, vw)}px`
      el.style.top = `${shift(y, h, vh)}px`
    }
    place()
    const observer = new ResizeObserver(place)
    observer.observe(el)
    window.addEventListener('resize', place)
    window.addEventListener('scroll', place, true)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', place)
      window.removeEventListener('scroll', place, true)
    }
  }, [side, ref])
  return <div ref={ref} {...props} className={`popover ${props.className ?? ''}`} />
}

export const docked =
  (el: Element): Anchor =>
  () => {
    const b = el.getBoundingClientRect()
    const panel = el.closest('.panel, .left')?.getBoundingClientRect() ?? b
    return new DOMRect(panel.x, b.y, panel.width, b.height)
  }

export function Dialog({ label, at, className, onClose, children }: { label: string; at: Element; className?: string; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => void dispatchEvent(new CustomEvent('cover', { detail: ref.current!.getBoundingClientRect() })), [])
  return createPortal(
    <div className="menu-backdrop">
      <Popover ref={ref} anchor={docked(at)} side="left" className={`picker ${className ?? 'options'}`} role="dialog" aria-label={label} tabIndex={-1} onClose={onClose}>
        <header className="picker-header">
          <h2>{label}</h2>
        </header>
        {children}
      </Popover>
    </div>,
    document.body,
  )
}

export function Modal({ ref: outer, onClose, ...props }: { ref?: RefObject<HTMLDialogElement | null>; onClose: () => void } & Omit<HTMLAttributes<HTMLDialogElement>, 'onClose' | 'onCancel' | 'onClick'>) {
  const own = useRef<HTMLDialogElement>(null)
  const ref = outer ?? own
  useLayoutEffect(() => ref.current!.showModal(), [ref])
  useLayer(ref, onClose)
  return (
    <dialog
      ref={ref}
      {...props}
      onCancel={(e) => {
        e.preventDefault()
        onClose()
      }}
      onClick={(e) => {
        const r = e.currentTarget.getBoundingClientRect()
        if (e.target === e.currentTarget && (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)) onClose()
      }}
    />
  )
}

export const closedByLeaving = (open: boolean, close: () => void) => ({
  onBlur: (e: FocusEvent<HTMLElement>) => {
    if (!e.currentTarget.contains(e.relatedTarget)) close()
  },
  onKeyDown: (e: ReactKeyboardEvent<HTMLElement>) => {
    if (e.key === 'Escape' && open) {
      e.stopPropagation()
      close()
    }
  },
})
