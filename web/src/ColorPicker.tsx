import {
  Fragment,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  type RefObject,
} from 'react'
import { createPortal } from 'react-dom'
import {
  alpha,
  cmykText,
  colorText,
  css,
  fromHsv,
  fromRgb,
  parseCmyk,
  parseHex,
  resolve,
  rgb as screen,
  toHsv,
  withAlpha,
  type Color,
  type ColorMode,
  type Hsv,
} from './color'
import { Field, Listbox, nextName, Select, Tabs, type Option } from './controls'
import type { Editor } from './editor'
import { Icon } from './icons'
import type { Scope, Swatch } from './model'
import { docked, Popover, type Anchor } from './Popover'

const hex = (rgb: number) => rgb.toString(16).padStart(6, '0').toUpperCase()
const clamp = (v: number) => Math.min(1, Math.max(0, v))
const INKS = ['Cyan', 'Magenta', 'Yellow', 'Black']
const INK_COLORS = ['#00a0e3', '#e5007e', '#ffed00', '#1d1d1b']

type Props = { label: string; color: Color; mode: ColorMode; scope: Scope; onChange: (c: Color) => void }

export function Chip({ color, scope }: { color: Color; scope: Scope }) {
  return <span className="chip" style={{ '--color': css(color, scope) } as CSSProperties} />
}

export const NO_SCOPE: Scope = { swatches: [], collections: [], variables: [], modes: {} }

export const ink = (c: Color, mode: ColorMode) => (typeof c === 'object' && 'cmyk' in c ? c.cmyk.map((v, i) => 'CMYK'.charAt(i) + Math.round(v * 100)).filter((s) => !/^.0$/.test(s)).join(' ') || 'K0' : mode === 'cmyk' ? 'RGB' : '')

export function SwatchOption({ swatch, mode, option, onPick }: { swatch: Swatch; mode: ColorMode; option: Option; onPick: () => void }) {
  const values = ink(swatch.color, mode)
  const kind = swatch.spot ? 'Spot color' : 'Process color'
  const warn = values === 'RGB'
  const inks = warn ? 'RGB only, converted to CMYK when printed' : colorText(swatch.color, NO_SCOPE)
  return (
    <button type="button" {...option} className="swatch-option" title={`${swatch.name} · ${kind} · ${inks}`} onClick={onPick}>
      <Chip color={swatch.color} scope={NO_SCOPE} />
      <span className="swatch-name">{swatch.name}</span>
      <span className="swatch-ink" data-ink={values} />
      {warn ? (
        <span className="swatch-warn">
          <Icon name="warn" />
        </span>
      ) : (
        swatch.spot ? <span className="badge">Spot</span> : <span />
      )}
    </button>
  )
}

export function ColorPicker({ chip, children, ...props }: Props & { editor?: Editor; chip?: ReactNode; children?: ReactNode }) {
  const [open, setOpen] = useState<Element | null>(null)
  const button = useRef<HTMLButtonElement>(null)
  return (
    <>
      <button
        ref={button}
        type="button"
        className="swatch"
        aria-label={props.label}
        title={props.label}
        aria-haspopup="dialog"
        aria-expanded={!!open}
        onClick={(e) => {
          const into = e.currentTarget.closest('dialog') ?? document.body
          setOpen((o) => (o ? null : into))
        }}
      >
        {chip ?? <Chip color={props.color} scope={props.scope} />}
      </button>
      {open &&
        createPortal(
          <Picker
            {...props}
            anchor={() => docked(button.current!)()}
            side="left"
            owner={button}
            onClose={(refocus) => {
              setOpen(null)
              if (refocus) button.current?.focus()
            }}
          >
            {children}
          </Picker>,
          open,
        )}
    </>
  )
}

const HARMONIES = { complementary: [0, 180], analogous: [-30, 0, 30], triadic: [0, 120, 240], split: [0, 150, 210], square: [0, 90, 180, 270] }
type Harmony = keyof typeof HARMONIES
const TABS = { custom: 'Custom', harmony: 'Harmony', swatches: 'Swatches' }
const HARMONY_NAMES: Record<Harmony, string> = { complementary: 'Complementary', analogous: 'Analogous', triadic: 'Triadic', split: 'Split complementary', square: 'Square' }

const harmony = ([h, s, v]: Hsv, rule: Harmony) => HARMONIES[rule].map((o): Hsv => [(h + o + 360) % 360, s, v])

function Wheel({ hsv, rule, set }: { hsv: Hsv; rule: Harmony; set: (hsv: Hsv) => void }) {
  const [h, s, v] = hsv
  const pick = (e: PointerEvent<HTMLDivElement>) => {
    if (!(e.buttons & 1)) return
    const r = e.currentTarget.getBoundingClientRect()
    const [x, y] = [((e.clientX - r.left) / r.width) * 2 - 1, ((e.clientY - r.top) / r.height) * 2 - 1]
    set([((Math.atan2(x, -y) * 180) / Math.PI + 360) % 360, clamp(Math.hypot(x, y)), v])
  }
  const step = (e: KeyboardEvent<HTMLDivElement>) => {
    const d = e.shiftKey ? 10 : 1
    const moves: Record<string, [number, number]> = { ArrowLeft: [-d, 0], ArrowRight: [d, 0], ArrowDown: [0, -d / 100], ArrowUp: [0, d / 100] }
    const move = moves[e.key]
    if (!move) return
    e.preventDefault()
    set([(h + move[0] + 360) % 360, clamp(s + move[1]), v])
  }
  return (
    <div
      className="picker-wheel"
      role="slider"
      tabIndex={0}
      aria-label="Hue and saturation"
      aria-valuenow={Math.round(h)}
      aria-valuetext={`Hue ${Math.round(h)}°, saturation ${Math.round(s * 100)}%`}
      style={{ '--dark': 1 - v } as CSSProperties}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId)
        pick(e)
      }}
      onPointerMove={pick}
      onKeyDown={step}
    >
      {harmony(hsv, rule).map((c, i) => {
        const a = (c[0] * Math.PI) / 180
        return (
          <span
            key={HARMONIES[rule][i]}
            className="picker-thumb"
            data-own={HARMONIES[rule][i] === 0 || undefined}
            style={{ left: `${50 + 50 * s * Math.sin(a)}%`, top: `${50 - 50 * s * Math.cos(a)}%`, background: `#${hex(fromHsv(c))}` }}
          />
        )
      })}
    </div>
  )
}

export function Picker({
  anchor,
  side,
  owner,
  editor,
  label,
  color,
  mode,
  scope,
  title = label,
  children,
  onChange,
  onClose,
}: Props & {
  anchor: Anchor
  side: 'left' | 'right'
  owner?: RefObject<HTMLElement | null>
  editor?: Editor
  title?: string
  children?: ReactNode
  onClose: (refocus: boolean) => void
}) {
  const ref = useRef<HTMLDivElement>(null)
  const bound = typeof color === 'object' ? ('swatch' in color ? color.swatch : 'variable' in color ? color.variable : null) : null
  const [tab, setTab] = useState<'custom' | 'harmony' | 'swatches'>(bound ? 'swatches' : 'custom')
  const [rule, setRule] = useState<Harmony>('complementary')
  const process = resolve(color, scope)
  const rgb = screen(process, scope)
  const [state, setState] = useState(() => ({ color, hsv: toHsv(rgb) }))
  if (state.color !== color) setState({ color, hsv: rgb === screen(state.color, scope) ? state.hsv : toHsv(rgb) })
  const colors = scope.variables.filter((v) => Object.values(v.values).some((x) => 'color' in x))
  const [h, s, v] = state.hsv

  const set = (hsv: Hsv) => {
    const next = fromRgb(fromHsv(hsv), process, mode)
    setState({ color: next, hsv })
    onChange(next)
  }
  const cmyk = typeof process === 'number' ? fromRgb(rgb, process, 'cmyk') : process

  useEffect(() => ref.current?.focus(), [])

  useEffect(() => {
    const down = (e: globalThis.PointerEvent) => {
      const t = e.target as Node
      if (!ref.current?.contains(t) && !owner?.current?.contains(t) && !(t instanceof Element && t.closest('[role=menu]'))) onClose(false)
    }
    const key = (e: globalThis.KeyboardEvent) => {
      if (e.key !== 'Escape') return
      e.preventDefault()
      e.stopPropagation()
      onClose(true)
    }
    document.addEventListener('pointerdown', down, true)
    document.addEventListener('keydown', key, true)
    return () => {
      document.removeEventListener('pointerdown', down, true)
      document.removeEventListener('keydown', key, true)
    }
  }, [owner, onClose])

  const pick = (e: PointerEvent<HTMLDivElement>) => {
    if (!(e.buttons & 1)) return
    const r = e.currentTarget.getBoundingClientRect()
    set([h, clamp((e.clientX - r.left) / r.width), clamp(1 - (e.clientY - r.top) / r.height)])
  }
  const step = (e: KeyboardEvent<HTMLDivElement>) => {
    const d = e.shiftKey ? 0.1 : 0.01
    const moves: Record<string, [number, number]> = { ArrowLeft: [-d, 0], ArrowRight: [d, 0], ArrowDown: [0, -d], ArrowUp: [0, d] }
    const move = moves[e.key]
    if (!move) return
    e.preventDefault()
    set([h, clamp(s + move[0]), clamp(v + move[1])])
  }
  const commitHex = (text: string) => {
    const v = parseHex(text)
    if (v !== null) set(toHsv(v))
  }

  return (
    <Popover
      ref={ref}
      anchor={anchor}
      side={side}
      className="picker"
      role="dialog"
      aria-label={label}
      tabIndex={-1}
      onCopy={(e) => {
        if (mode !== 'cmyk' || typeof cmyk === 'number' || !('cmyk' in cmyk)) return
        e.clipboardData.setData('text/plain', cmykText(cmyk.cmyk))
        e.preventDefault()
      }}
      onPaste={(e) => {
        const values = mode === 'cmyk' ? parseCmyk(e.clipboardData.getData('text/plain')) : null
        if (!values) return
        e.preventDefault()
        onChange({ cmyk: values, alpha: alpha(process) / 100 })
      }}
    >
      <header className="picker-header">
        <h2>{title}</h2>
        {editor && (
          <button
            type="button"
            className="icon-button"
            aria-label="Add to swatches"
            title="Add to swatches"
            onClick={() => {
              const name = nextName('Swatch', scope.swatches.map((s) => s.name))
              const [swatch] = editor.apply({ type: 'addSwatch', name, color: withAlpha(process, 100), spot: false })
              if (!swatch) return
              onChange({ swatch, tint: 1, alpha: alpha(process) / 100 })
              setTab('swatches')
            }}
          >
            <Icon name="plus" />
          </button>
        )}
      </header>
      {children}
      <Tabs label="Color" tabs={editor || scope.swatches.length + colors.length ? (['custom', 'harmony', 'swatches'] as const) : (['custom', 'harmony'] as const)} value={tab} name={(t) => TABS[t]} onChange={setTab} />
      {tab === 'harmony' ? (
        <>
          <Wheel hsv={state.hsv} rule={rule} set={set} />
          <Select label="Harmony" value={rule} options={HARMONY_NAMES} onChange={setRule} />
          <div className="picker-harmony" role="group" aria-label="Harmony colors">
            {harmony(state.hsv, rule).map((c, i) => (
              <button key={HARMONIES[rule][i]} type="button" aria-label={`Harmony color #${hex(fromHsv(c))}`} title={`#${hex(fromHsv(c))}`} style={{ background: `#${hex(fromHsv(c))}` }} onClick={() => set(c)} />
            ))}
          </div>
          {editor && (
            <button
              type="button"
              className="button"
              onClick={() =>
                editor.batch(() => {
                  const names = scope.swatches.map((s) => s.name)
                  for (const c of harmony(state.hsv, rule)) {
                    names.push(nextName('Swatch', names))
                    editor.apply({ type: 'addSwatch', name: names.at(-1)!, color: withAlpha(fromRgb(fromHsv(c), process, mode), 100), spot: false })
                  }
                  setTab('swatches')
                })
              }
            >
              Add harmony to swatches
            </button>
          )}
        </>
      ) : tab === 'swatches' ? (
        <Listbox
          label="Swatches"
          className="swatch-list"
          items={[...colors.map((v) => v.id), ...scope.swatches.map((s) => s.id)]}
          selected={(id) => id === bound}
          empty={<p className="empty">No swatches or color variables yet.</p>}
        >
          {(option) => (
            <>
              {colors.length > 0 && <h3>Variables</h3>}
              {colors.map((v) => (
                <button
                  key={v.id}
                  type="button"
                  {...option(v.id)}
                  className="swatch-option"
                  title={v.name}
                  onClick={() => {
                    onChange({ variable: v.id, alpha: 1 })
                    onClose(true)
                  }}
                >
                  <Chip color={{ variable: v.id, alpha: 1 }} scope={scope} />
                  <span className="swatch-name">{v.name}</span>
                </button>
              ))}
              {colors.length > 0 && scope.swatches.length > 0 && <h3>Swatches</h3>}
              {scope.swatches.map((sw) => (
                <SwatchOption
                  key={sw.id}
                  swatch={sw}
                  mode={mode}
                  option={option(sw.id)}
                  onPick={() => {
                    onChange({ swatch: sw.id, tint: 1, alpha: 1 })
                    onClose(true)
                  }}
                />
              ))}
            </>
          )}
        </Listbox>
      ) : (
        <>
          <div
            className="picker-area"
            role="slider"
            tabIndex={0}
            aria-label="Saturation and brightness"
            aria-valuenow={Math.round(s * 100)}
            aria-valuetext={`Saturation ${Math.round(s * 100)}%, brightness ${Math.round(v * 100)}%`}
            style={{ backgroundColor: `hsl(${h} 100% 50%)` }}
            onPointerDown={(e) => {
              e.currentTarget.setPointerCapture(e.pointerId)
              pick(e)
            }}
            onPointerMove={pick}
            onKeyDown={step}
          >
            <span className="picker-thumb" style={{ left: `${s * 100}%`, top: `${(1 - v) * 100}%`, background: `#${hex(rgb)}` }} />
          </div>
          <div className="picker-sliders">
            <input
              type="range"
              className="picker-hue"
              aria-label="Hue"
              min={0}
              max={360}
              value={h}
              onChange={(e) => set([Number(e.currentTarget.value), s, v])}
            />
            <input
              type="range"
              className="picker-alpha"
              aria-label="Opacity"
              min={0}
              max={100}
              value={Math.round(alpha(process))}
              style={{ '--color': `#${hex(rgb)}` } as CSSProperties}
              onChange={(e) => onChange(withAlpha(process, Number(e.currentTarget.value)))}
            />
          </div>
          {mode === 'cmyk' && typeof cmyk !== 'number' && 'cmyk' in cmyk && (
            <div className="picker-inks">
              {INKS.map((ink, i) => {
                const put = (p: number) => onChange({ ...cmyk, cmyk: cmyk.cmyk.map((c, j) => (j === i ? clamp(p / 100) : c)) })
                const c = Math.round((cmyk.cmyk[i] ?? 0) * 100)
                return (
                  <Fragment key={ink}>
                    <input type="range" aria-label={ink} style={{ '--ink': INK_COLORS[i] } as CSSProperties} min={0} max={100} value={c} onChange={(e) => put(Number(e.currentTarget.value))} />
                    <Field label={'CMYK'.charAt(i)} title={ink} unit="" value={c} onCommit={put} />
                  </Fragment>
                )
              })}
            </div>
          )}
          <div className="row">
            <label className="field" title={mode === 'cmyk' ? 'The screen color of these inks; a hex converts to CMYK' : undefined}>
              <span className="field-label">{mode === 'cmyk' ? 'RGB' : 'Hex'}</span>
              <input
                key={rgb}
                name="hex"
                aria-label="Hex"
                autoComplete="off"
                spellCheck={false}
                defaultValue={`#${hex(rgb)}`}
                onFocus={(e) => e.currentTarget.select()}
                onBlur={(e) => commitHex(e.currentTarget.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') commitHex(e.currentTarget.value)
                }}
              />
            </label>
          </div>
        </>
      )}
    </Popover>
  )
}
