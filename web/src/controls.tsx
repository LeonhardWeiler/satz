import './index.css'
import { createContext, Fragment, use, useId, useRef, useState, type ComponentProps, type CSSProperties, type KeyboardEvent, type MouseEvent, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react'
import { createPortal, flushSync } from 'react-dom'
import { ACTIONS, type ActionId } from './commands'
import { keyName } from './keys'
import { MAC } from './textEdit'
import { ContextMenu } from './ContextMenu'
import { evalExpr, limits, round, step } from './field'
import { Icon, type IconName } from './icons'
import { Popover, type Anchor } from './Popover'
import type { Typeface } from './model'
import { MAX_LENGTH, UNITS, load, store, useSettings } from './settings'
import './controls.css'

export const FOCUSABLE = 'button:enabled, input:enabled, select:enabled, textarea:enabled, a[href], [tabindex]:not([tabindex="-1"])'

export const LINE: Record<string, number> = { ArrowUp: -1, ArrowDown: 1 }
const ROW: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1 }

export function rove(e: KeyboardEvent, items: Element[], steps: Record<string, number>) {
  const i = items.indexOf(e.target as Element)
  const next = i < 0 ? undefined : (items[e.key === 'Home' ? 0 : e.key === 'End' ? items.length - 1 : i + (steps[e.key] ?? NaN)] as HTMLElement | undefined)
  if (!next) return
  e.preventDefault()
  next.focus()
  return next
}

const all = (e: KeyboardEvent<HTMLElement>, selector: string) => [...e.currentTarget.querySelectorAll(selector)]

export function Tabs<T extends string>({ label, tabs, value, name = (t) => t, onChange }: { label: string; tabs: readonly T[]; value: T; name?: (t: T) => string; onChange: (t: T) => void }) {
  const stop = tabs.includes(value) ? value : tabs[0]
  return (
    <div className="tabs" role="tablist" aria-label={label} onKeyDown={(e) => rove(e, all(e, '[role=tab]'), ROW)?.click()}>
      {tabs.map((t) => (
        <button key={t} type="button" role="tab" aria-selected={value === t} tabIndex={t === stop ? 0 : -1} onClick={() => onChange(t)}>
          {name(t)}
        </button>
      ))}
    </div>
  )
}

export type Radio = { role: 'radio'; 'aria-checked': boolean; tabIndex: number; disabled: boolean }

export function RadioGroup<T>({
  label,
  className,
  items,
  checked,
  disabled = () => false,
  columns,
  children,
}: {
  label: string
  className?: string
  items: readonly T[]
  checked: (t: T) => boolean
  disabled?: (t: T) => boolean
  columns?: number
  children: (radio: (t: T) => Radio) => ReactNode
}) {
  const stop = items.find((t) => checked(t) && !disabled(t)) ?? items.find((t) => !disabled(t))
  const steps = columns ? { ...ROW, ArrowUp: -columns, ArrowDown: columns } : { ...ROW, ...LINE }
  return (
    <div role="radiogroup" aria-label={label} className={className} onKeyDown={(e) => rove(e, all(e, '[role=radio]:not(:disabled)'), steps)?.click()}>
      {children((t) => ({ role: 'radio', 'aria-checked': checked(t), tabIndex: t === stop ? 0 : -1, disabled: disabled(t) }))}
    </div>
  )
}

export type Option = { role: 'option'; 'aria-selected': boolean; tabIndex?: number }

export function Listbox<T>({
  label,
  items,
  selected,
  active,
  empty,
  anchor,
  side = 'left',
  children,
  onKeyDown,
  ...props
}: {
  label: string
  items: readonly T[]
  selected: (t: T) => boolean
  active?: string | null
  empty?: ReactNode
  anchor?: Anchor
  side?: ComponentProps<typeof Popover>['side']
  children: (option: (t: T) => Option) => ReactNode
} & Omit<ComponentProps<typeof Popover>, 'children' | 'anchor' | 'side'>) {
  const stop = items.find(selected) ?? items[0]
  const own = active === undefined
  const box =
    !items.length && empty !== undefined
      ? { ...props, children: empty }
      : {
          ...props,
          role: 'listbox',
          'aria-label': label,
          'aria-activedescendant': active ?? undefined,
          onKeyDown: (e: KeyboardEvent<HTMLDivElement>) => {
            onKeyDown?.(e)
            if (own && !e.defaultPrevented) rove(e, all(e, '[role=option]:not(:disabled)'), LINE)
          },
          children: children((t) => (own ? { role: 'option', 'aria-selected': selected(t), tabIndex: t === stop ? 0 : -1 } : { role: 'option', 'aria-selected': selected(t) })),
        }
  return anchor ? <Popover anchor={anchor} side={side} {...box} /> : <div {...box} />
}

const MENU_ITEMS = '.menu-search, [role^=menuitem]:not(:disabled)'

export function Menu({ label, className, onKeyDown, ...props }: { label: string } & ComponentProps<typeof Popover>) {
  return (
    <Popover
      {...props}
      role="menu"
      aria-label={label}
      className={`menu ${className ?? ''}`}
      onKeyDown={(e) => {
        onKeyDown?.(e)
        if (e.defaultPrevented) return
        const items = all(e, MENU_ITEMS)
        if (e.target instanceof HTMLInputElement) return void (e.key in LINE && rove(e, items, LINE))
        if (rove(e, items, LINE) || e.key.length !== 1) return
        const from = items.indexOf(e.target as Element) + 1
        const key = e.key.toLowerCase()
        ;([...items.slice(from), ...items.slice(0, from)].find((el) => el.textContent.toLowerCase().startsWith(key)) as HTMLElement | undefined)?.focus()
      }}
    />
  )
}

const VARIANTS = { icon: 'icon-button', tool: 'tool', primary: 'primary', secondary: 'button' }

export function Button({
  variant,
  label,
  tip,
  action,
  icon,
  danger,
  className,
  children,
  ...props
}: { variant?: keyof typeof VARIANTS; label?: string | undefined; tip?: string; action?: ActionId | undefined; icon?: IconName; danger?: boolean } & Omit<ComponentProps<'button'>, 'title' | 'aria-label'>) {
  const name = label ?? (action && ACTIONS[action].title)
  return (
    <button type="button" className={[variant && VARIANTS[variant], danger && 'danger', className].filter(Boolean).join(' ') || undefined} aria-label={name} title={tip ?? name} data-action={action} {...props}>
      {icon && <Icon name={icon} />}
      {children}
    </button>
  )
}

export function MenuItem({ checked, danger, className, ...props }: { checked?: boolean | undefined; danger?: boolean | undefined } & ComponentProps<'button'>) {
  return <button type="button" role={checked === undefined ? 'menuitem' : 'menuitemradio'} aria-checked={checked} className={['menu-item', danger && 'danger', className].filter(Boolean).join(' ')} {...props} />
}

export function Field({
  label,
  value,
  unit: given,
  onCommit,
  readOnly,
  zero,
  int,
  digits = given === '%' ? 0 : 2,
  min = 0,
  max = given === 'length' || given === 'pt' ? MAX_LENGTH : Infinity,
  reset,
  title: name = typeof label === 'string' ? label : undefined,
}: {
  label: ReactNode
  value: number | null
  unit: string
  onCommit?: (v: number) => void
  readOnly?: boolean
  zero?: string | undefined
  int?: boolean
  digits?: number
  min?: number
  max?: number
  reset?: number | undefined
  title?: string
}) {
  const [draft, setDraft] = useState<string | null>(null)
  const [bad, setBad] = useState(false)
  const [scrub, setScrub] = useState(false)
  const id = useId()
  const lengths = useSettings().unit
  const unit = given === 'length' ? lengths : given
  const per = given === 'length' ? UNITS[lengths] : 1
  const title = name && unit ? `${name} in ${unit}` : (name ?? unit)
  const shown = value === null ? null : round(value / per, digits)
  const put = (v: number) => {
    const c = zero && v === 0 ? 0 : Math.min(max / per, Math.max(min / per, v))
    onCommit?.((int ? Math.round(c) : round(c, digits)) * per)
  }
  const edit = !readOnly && onCommit && shown !== null
  const cur = shown ?? 0
  const [atMin, atMax] = limits(cur, min, max, per, digits)
  const commit = () => {
    setDraft(null)
    if (draft === null) return
    const v = zero && ['', zero.toLowerCase()].includes(draft.trim().toLowerCase()) ? 0 : evalExpr(draft, cur, unit)
    if (v === null) setBad(true)
    else put(v)
  }
  const bump = (d: number) => edit && put(cur + d)
  return (
    <label htmlFor={id} className={`field${int ? ' int' : ''}${bad ? ' bad' : ''}${scrub ? ' scrub' : ''}`} title={bad ? `${title}: not a number, e.g. 12, 10+5 or 1cm` : title}>
      {label && (
        <span
          className={`field-label${edit ? ' scrubs' : ''}`}
          onClick={(e) => e.preventDefault()}
          onDoubleClick={() => edit && reset !== undefined && onCommit(reset)}
          onPointerDown={(e) => {
            if (!edit) return
            e.preventDefault()
            const x0 = e.clientX
            const target = e.currentTarget
            target.setPointerCapture(e.pointerId)
            setScrub(true)
            setBad(false)
            document.documentElement.classList.add('scrubbing')
            const move = (m: PointerEvent) => put(cur + Math.round((m.clientX - x0) / 2) * step(m, int))
            target.addEventListener('pointermove', move)
            target.addEventListener(
              'lostpointercapture',
              () => {
                target.removeEventListener('pointermove', move)
                setScrub(false)
                document.documentElement.classList.remove('scrubbing')
              },
              { once: true },
            )
          }}
        >
          {label}
        </span>
      )}
      {int && edit && (
        <button type="button" className="field-step" tabIndex={-1} aria-label={`Decrease ${title}`} disabled={atMin} onClick={(e) => bump(-step(e, true))}>
          <Icon name="minus" />
        </button>
      )}
      <input
        id={id}
        name={title.toLowerCase().replaceAll(' ', '-')}
        aria-label={title}
        aria-invalid={bad || undefined}
        inputMode="decimal"
        autoComplete="off"
        spellCheck={false}
        readOnly={readOnly}
        placeholder={zero}
        data-mixed={(draft === null && shown === null) || undefined}
        value={draft ?? (shown === null ? 'Mixed' : shown === 0 && zero ? '' : String(shown))}
        onChange={(e) => {
          setDraft(e.currentTarget.value)
          setBad(false)
        }}
        onFocus={(e) => {
          e.currentTarget.select()
          setBad(false)
        }}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault()
            const input = e.currentTarget
            flushSync(() => input.blur())
            input.closest<HTMLElement>('.popover[tabindex]')?.focus()
            input.form?.requestSubmit()
          } else if (e.key === 'Escape') {
            flushSync(() => setDraft(null))
            e.currentTarget.blur()
          } else if ((e.key === 'ArrowUp' || e.key === 'ArrowDown') && edit) {
            e.preventDefault()
            setDraft(null)
            put(cur + (e.key === 'ArrowUp' ? 1 : -1) * step(e, int))
            const input = e.currentTarget
            requestAnimationFrame(() => input.select())
          }
        }}
      />
      {(draft !== null || (shown !== null && !(shown === 0 && zero))) && unit && (
        <span className="field-unit" data-unit={unit}>
          {unit}
        </span>
      )}
      {int && edit && (
        <button type="button" className="field-step" tabIndex={-1} aria-label={`Increase ${title}`} disabled={atMax} onClick={(e) => bump(step(e, true))}>
          <Icon name="plus" />
        </button>
      )}
    </label>
  )
}

export function NameInput({ label, value, autoFocus, blank, onCommit }: { label: string; value: string; autoFocus?: boolean; blank?: boolean; onCommit: (v: string) => unknown }) {
  return (
    <input
      key={value}
      autoFocus={autoFocus}
      onFocus={(e) => autoFocus && e.currentTarget.select()}
      className="name-input"
      name={label.toLowerCase().replaceAll(' ', '-')}
      aria-label={label}
      autoComplete="off"
      spellCheck={false}
      defaultValue={value}
      onBlur={(e) => {
        const v = e.currentTarget.value.trim()
        if (!((v || blank) && v !== value && onCommit(v) !== false)) e.currentTarget.value = value
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === 'Escape') {
          e.preventDefault()
          if (e.key === 'Escape') e.currentTarget.value = value
          e.currentTarget.blur()
        }
      }}
    />
  )
}

export const nextName = (prefix: string, names: string[]) => `${prefix} ${Math.max(0, ...names.map((n) => (n.startsWith(`${prefix} `) ? Number(n.slice(prefix.length + 1)) || 0 : 0))) + 1}`

export function Select<T extends string>({
  label,
  value,
  options,
  disabled = [],
  breaks = [],
  prefix,
  search,
  wide,
  figures,
  onChange,
}: {
  label: string
  value: T | null
  options: Record<T, string>
  disabled?: T[]
  breaks?: T[]
  prefix?: ReactNode
  search?: boolean
  wide?: boolean
  figures?: Record<T, ReactNode> & { only?: boolean }
  onChange: (v: T) => void
}) {
  const ref = useRef<HTMLButtonElement>(null)
  const menu = useId()
  const [host, setHost] = useState<Element | null>(null)
  const open = (e: { currentTarget: Element }) => setHost(e.currentTarget.closest('dialog') ?? document.body)
  return (
    <>
      <button
        ref={ref}
        type="button"
        className={wide ? 'select wide' : 'select'}
        role="combobox"
        aria-label={label}
        aria-controls={host ? menu : undefined}
        aria-expanded={!!host}
        aria-haspopup="menu"
        disabled={Object.keys(options).length < 2 && value !== null}
        onClick={open}
        onKeyDown={(e) => {
          if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
          e.preventDefault()
          open(e)
        }}
      >
        {prefix && <span className="select-prefix">{prefix}</span>}
        <span data-mixed={value === null || undefined}>
          {value !== null && figures?.[value]}
          {value === null ? 'Mixed' : !figures?.only && options[value]}
        </span>
        <Icon name="chevron" />
      </button>
      {host &&
        createPortal(
          <ContextMenu
            id={menu}
            anchor={() => ref.current!.getBoundingClientRect()}
            side="bottom"
            label={label}
            search={search}
            onClose={() => setHost(null)}
            items={(Object.keys(options) as T[]).flatMap((v) => [{ label: options[v], figure: figures?.[v], run: () => onChange(v), disabled: disabled.includes(v), checked: v === value }, ...(breaks.includes(v) ? [null] : [])])}
          />,
          host,
        )}
    </>
  )
}

export function MenuButton({ icon, title, items }: { icon: IconName; title: string; items: ComponentProps<typeof ContextMenu>['items'] }) {
  const [at, setAt] = useState<DOMRect | null>(null)
  return (
    <>
      <Button variant="icon" label={title} aria-haspopup="menu" aria-expanded={!!at} onClick={(e) => setAt(e.currentTarget.getBoundingClientRect())} icon={icon} />
      {at && createPortal(<ContextMenu anchor={() => at} side="bottom" label={title} onClose={() => setAt(null)} items={items} />, document.body)}
    </>
  )
}

const ADD = '\0add'

export function FontSelect({ label, faces, missing = [], value, compact, onAdd, onChange }: { label: string; faces: Typeface[]; missing?: string[]; value: string | null; compact?: boolean; onAdd?: () => void; onChange: (f: Typeface) => void }) {
  const family = (f: Typeface) => f.family || f.name
  const face = faces.find((f) => f.hash === value)
  const families: Record<string, string> = Object.fromEntries(faces.map((f) => [family(f), family(f)]))
  const last = Object.keys(families).at(-1)
  if (onAdd) families[ADD] = 'Add font…'
  const styles = faces.filter((f) => face && family(f) === family(face))
  const pick = (name: string) => {
    if (name === ADD) return onAdd!()
    const all = faces.filter((f) => family(f) === name && !missing.includes(f.hash))
    const styled = (s?: string) => all.find((f) => f.style === s)
    const f = styled(face?.style) ?? styled('Regular') ?? all[0]
    if (f) onChange(f)
  }
  if (compact)
    return (
      <Select
        label={label}
        value={face?.hash ?? null}
        options={Object.fromEntries(faces.map((f) => [f.hash, f.family ? `${f.family} ${f.style}` : f.name]))}
        disabled={missing}
        search
        onChange={(hash) => onChange(faces.find((f) => f.hash === hash)!)}
      />
    )
  return (
    <div className="grid">
      <Select label={label} value={face ? family(face) : null} options={families} breaks={onAdd && last ? [last] : []} search wide onChange={pick} />
      <Select label={`${label} style`} value={face?.hash ?? null} options={Object.fromEntries(styles.map((f) => [f.hash, f.style || f.name]))} disabled={missing} onChange={(hash) => onChange(faces.find((f) => f.hash === hash)!)} />
    </div>
  )
}

export const SectionLevel = createContext<'h2' | 'h3'>('h3')

export function Section({ title, onAdd, actions, children }: { title: string; onAdd?: (e: MouseEvent<HTMLButtonElement>) => void; actions?: ReactNode; children?: ReactNode }) {
  const add = `Add ${title.toLowerCase().replace(/s$/, '')}`
  const level = use(SectionLevel)
  return (
    <section className="section" aria-label={title}>
      <header className="section-header">
        {level === 'h2' ? <h2>{title}</h2> : <h3>{title}</h3>}
        {actions}
        {onAdd && (
          <Button
            variant="icon"
            label={add}
            onClick={(e) => {
              const body = e.currentTarget.closest('section')!.querySelector('.section-body')!
              onAdd(e)
              requestAnimationFrame(() => document.activeElement === document.body && body.querySelector<HTMLElement>(FOCUSABLE)?.focus())
            }}
            icon="plus"
          />
        )}
      </header>
      <div className="section-body">{children}</div>
    </section>
  )
}

export function RowActions({ what, visible, onToggle, onRemove }: { what: string; visible: boolean; onToggle: () => void; onRemove: () => void }) {
  return (
    <>
      <Button variant="icon" label={`${visible ? 'Hide' : 'Show'} ${what}`} data-off={!visible || undefined} onClick={onToggle} icon={visible ? 'eye' : 'eyeOff'} />
      <Button variant="icon" label={`Remove ${what}`} onClick={onRemove} icon="minus" />
    </>
  )
}

export function Segmented<T extends string>({
  label,
  value,
  options,
  disabled,
  prefix,
  text,
  onChange,
}: {
  label: string
  value: T | null
  options: readonly (readonly [T, string, IconName?])[]
  disabled?: (v: T) => boolean
  prefix?: string
  text?: boolean
  onChange: (v: T) => void
}) {
  return (
    <RadioGroup label={label} className="segmented" items={options} checked={([v]) => value === v} disabled={([v]) => !!disabled?.(v)}>
      {(radio) => (
        <>
          {prefix && <span className="field-label">{prefix}</span>}
          {options.map((o) => (
            <button key={o[0]} type="button" {...radio(o)} aria-label={o[1]} title={o[1]} onClick={() => onChange(o[0])}>
              {text || !o[2] ? o[1] : <Icon name={o[2]} />}
            </button>
          ))}
        </>
      )}
    </RadioGroup>
  )
}

const SIZES = 'satz.panels'
const sizes = load(SIZES, { left: 0, right: 0 })

export function restorePanels() {
  for (const [side, v] of Object.entries(sizes)) if (v) document.documentElement.style.setProperty(`--${side}-size`, `${v}px`)
}

export function Splitter({
  label,
  value,
  range: [lo, hi],
  flip,
  className,
  style,
  onChange,
  onReset,
  onDone,
}: {
  label: string
  value: number
  range: [number, number]
  flip?: boolean
  className: string
  style?: CSSProperties
  onChange: (v: number) => void
  onReset: () => void
  onDone?: () => void
}) {
  const grab = useRef(0)
  const at = (e: ReactPointerEvent<HTMLElement>) => (flip ? innerWidth - e.clientX : e.clientX)
  const set = (v: number) => onChange(Math.round(Math.min(hi, Math.max(lo, v))))
  return (
    <div
      className={className}
      style={style}
      role="separator"
      tabIndex={0}
      aria-label={label}
      aria-orientation="vertical"
      aria-valuenow={value}
      aria-valuemin={lo}
      aria-valuemax={hi}
      onPointerDown={(e) => {
        grab.current = at(e) - value
        e.currentTarget.setPointerCapture(e.pointerId)
        e.preventDefault()
      }}
      onPointerMove={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId)) set(at(e) - grab.current)
      }}
      onLostPointerCapture={onDone}
      onDoubleClick={onReset}
      onKeyDown={(e) => {
        const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]
        if (d && !e.altKey && !e.ctrlKey && !e.metaKey) set(value + d * (flip ? -1 : 1) * (e.shiftKey ? 40 : 8))
        else if (e.key === 'Home') set(lo)
        else if (e.key === 'End') set(hi)
        else if (e.key === 'Enter') onReset()
        else return
        e.preventDefault()
        if (e.key !== 'Enter') onDone?.()
      }}
    />
  )
}

const PANEL_WIDTHS = { left: 240, right: 300 }

export function Edge({ side }: { side: 'left' | 'right' }) {
  const [width, setWidth] = useState(sizes[side] || PANEL_WIDTHS[side])
  return (
    <Splitter
      className="edge"
      label={side === 'left' ? 'Left panel width' : 'Right panel width'}
      value={width}
      range={[200, 560]}
      flip={side === 'right'}
      onChange={(v) => {
        document.documentElement.style.setProperty(`--${side}-size`, `${v}px`)
        sizes[side] = v
        setWidth(v)
      }}
      onDone={() => store(SIZES, sizes)}
      onReset={() => {
        document.documentElement.style.removeProperty(`--${side}-size`)
        sizes[side] = 0
        setWidth(PANEL_WIDTHS[side])
        store(SIZES, sizes)
      }}
    />
  )
}

export function Check({ label, value, disabled, className = 'check', set }: { label: ReactNode; value: boolean | null; disabled?: boolean; className?: string; set: (v: boolean) => void }) {
  return (
    <label className={className}>
      <input
        type="checkbox"
        checked={value === true}
        disabled={disabled}
        ref={(el) => {
          if (el) el.indeterminate = value === null
        }}
        onChange={(e) => set(e.currentTarget.checked)}
      />
      {label}
    </label>
  )
}

const KEYCAP = /^(Ctrl|Alt|Shift|Space|Enter|Esc|Tab|Del|Backspace|Home|End|PgUp|PgDn|F\d+|[^a-z])$/

export function Keys({ keys }: { keys: string }) {
  const parts: [cap: boolean, text: string][] = []
  let mod = false
  for (const k of keys.split(' ')) {
    const cap = KEYCAP.test(k)
    const last = parts.at(-1)
    if (cap && last?.[0] && mod) last[1] += (MAC ? '' : '+') + keyName(k)
    else if (!cap && last && !last[0]) last[1] += ' ' + k
    else parts.push([cap, cap ? keyName(k) : k])
    mod = /^(Ctrl|Alt|Shift)$/.test(k)
  }
  return <span className="keys">{parts.map(([cap, t]) => (cap ? <kbd key={t}>{t}</kbd> : <em key={t}>{t}</em>))}</span>
}

const move = <T,>(list: T[], from: number, to: number) => list.toSpliced(from, 1).toSpliced(to, 0, ...list.slice(from, from + 1))

export function useRowKeys<T>(list: T[]): [number[], (i: number) => T[], (from: number, to: number) => T[]] {
  const [kept, setKept] = useState<number[]>([])
  const top = Math.max(-1, ...kept)
  const keys = list.map((_, j) => kept[j] ?? top + 1 + j - kept.length)
  return [
    keys,
    (i) => {
      setKept(keys.toSpliced(i, 1))
      return list.toSpliced(i, 1)
    },
    (from, to) => {
      setKept(move(keys, from, to))
      return move(list, from, to)
    },
  ]
}

export const SIDES = [
  ['Top', 'sideTop'],
  ['Right', 'sideRight'],
  ['Bottom', 'sideBottom'],
  ['Left', 'sideLeft'],
] as const satisfies [string, IconName][]
type Side = (typeof SIDES)[number][0]

export function useSides(what: string, id: string, values: (number | null)[], opened?: boolean): [boolean, ReactNode] {
  const [shown, setShown] = useState<{ id: string; each: boolean } | null>(null)
  const each = (shown?.id === id ? shown.each : values.some((v) => v !== values[0])) || !!opened
  return [each, <SidesToggle what={what} pressed={each} disabled={opened} onClick={() => setShown({ id, each: !each })} />]
}

export function Sides({ what, values, each, renderField = (_, f) => f, set }: { what: string; values: (number | null)[]; each: boolean; renderField?: (side: Side, field: ReactNode) => ReactNode; set: (values: (number | null)[]) => void }) {
  if (!each)
    return (
      <Field label={<Icon name="padding" />} title={`${what.charAt(0).toUpperCase()}${what.slice(1)}`} unit="length" reset={0} value={values.every((v) => v === values[0]) ? (values[0] ?? null) : null} onCommit={(v) => set(values.map(() => v))} />
    )
  return SIDES.map(([side, icon], i) => <Fragment key={side}>{renderField(side, <Field label={<Icon name={icon} />} title={`${side} ${what}`} unit="length" reset={0} value={values[i] ?? null} onCommit={(v) => set(values.with(i, v))} />)}</Fragment>)
}

export function SidesToggle({ what, pressed, disabled, onClick }: { what: string; pressed: boolean | null; disabled?: boolean | undefined; onClick: () => void }) {
  const title = `${what.charAt(0).toUpperCase()}${what.slice(1)} of each side`
  return <Button variant="icon" label={title} aria-pressed={pressed ?? 'mixed'} disabled={disabled} onClick={onClick} icon="sides" />
}

export function Group({ title, action, children }: { title: string; action?: ReactNode; children?: ReactNode }) {
  return (
    <div role="group" aria-label={title} className="options-group">
      <header>
        <h4>{title}</h4>
        {action}
      </header>
      {children && <div className="grid">{children}</div>}
    </div>
  )
}

export function useMore(label: string, title: string, used: boolean): [boolean, ReactNode] {
  const [open, setOpen] = useState(false)
  return [open || used, !used && <Button variant="icon" label={label} tip={title} aria-expanded={open} onClick={() => setOpen(!open)} icon="more" />]
}
