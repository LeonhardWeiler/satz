import { neutral, solid } from './color'
import { Button, Check, Field, Group, NameInput, Section, Segmented, Select, SIDES, SidesToggle, useMore, useRowKeys } from './controls'
import { useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { ContextMenu, type Item } from './ContextMenu'
import { bounds, ends, MM, scopeOf, useEditor, type Editor } from './editor'
import { Icon, KindIcon } from './icons'
import { ColorModeSelect, FORMATS, GridFields, ORIENTATIONS, formatOf } from './Start'
import { canLink, pickProfile } from './file'
import { length, setSettings, useSettings } from './settings'
import type { Bindable as Prop, Blend, Constraint, Command, DateFormat, Grid, LineStyle, Node, Page, Props, Section as Numbers, Anchoring, TextNode, Wrap } from './model'
import { isOpen, pageName, radiusOf, rounded } from './model'
import { align, ALIGNS, BOOLEANS, combinable, combine, frameOf, rowOf, setGap } from './align'
import { AutoLayout, flows, Sizing } from './AutoLayout'
import { EffectList, PaintList } from './Paints'
import { ContentsSection, sameOf, TextFrameSection, TextSection } from './Text'
import { Bindable, ModeSelects } from './Variables'
import { TableSection } from './Table'

const turnOf = (n: Node): number | null => {
  if (n.kind !== 'group') return n.rotation
  return sameOf(n.children, turnOf)
}
const WRAPS: Record<Wrap, string> = { none: 'None', around: 'Around', jump: 'Jump' }
const ANCHORINGS = [['inline', 'Inline'], ['custom', 'Custom']] as const satisfies readonly (readonly [Anchoring, string])[]
const BLENDS: Record<Blend, string> = {
  normal: 'Normal', darken: 'Darken', multiply: 'Multiply', colorBurn: 'Color burn',
  lighten: 'Lighten', screen: 'Screen', colorDodge: 'Color dodge',
  overlay: 'Overlay', softLight: 'Soft light', hardLight: 'Hard light',
  difference: 'Difference', exclusion: 'Exclusion',
  hue: 'Hue', saturation: 'Saturation', color: 'Color', luminosity: 'Luminosity',
}
const BLEND_GROUPS: Blend[] = ['normal', 'colorBurn', 'colorDodge', 'hardLight', 'exclusion']
const DASHES: Record<LineStyle, string> = { solid: 'M1 4h22', dashed: 'M1 4h5M10 4h5M19 4h4', dotted: 'M2 4h.01M7 4h.01M12 4h.01M17 4h.01M22 4h.01', wavy: 'M1 4q2.75-3 5.5 0t5.5 0 5.5 0 5.5 0', zigzag: 'M1 5.5l2.75-3 2.75 3 2.75-3 2.75 3 2.75-3 2.75 3 2.75-3 2.75 3' }
const LINE_STYLES = Object.fromEntries(
  Object.entries(DASHES).map(([k, d]) => [
    k,
    <>
      <svg className="dash" viewBox="0 0 24 8" aria-hidden="true">
        <path d={d} />
      </svg>
      <span className="dash-name">{k.charAt(0).toUpperCase() + k.slice(1)}</span>
    </>,
  ]),
) as Record<LineStyle, ReactNode>
const end = (d: string, name: string) => (
  <>
    <svg className="dash" viewBox="0 0 24 8" aria-hidden="true">
      <path d={d} />
    </svg>
    {name}
  </>
)
export const ARROWS = {
  start: { none: end('M1 4h22', 'None'), arrow: end('M23 4H2M5 1 2 4l3 3', 'Arrow') },
  end: { none: end('M1 4h22', 'None'), arrow: end('M1 4h22M19 1l3 3-3 3', 'Arrow') },
}

const STROKE_ALIGNS = [
  ['inside', 'Inside', 'strokeInside'],
  ['center', 'Center', 'strokeCenter'],
  ['outside', 'Outside', 'strokeOutside'],
] as const
const JOINS = [
  ['miter', 'Miter join', 'joinMiter'],
  ['round', 'Round join', 'joinRound'],
  ['bevel', 'Bevel join', 'joinBevel'],
] as const
const CAPS = [
  ['none', 'No cap', 'capNone'],
  ['round', 'Round cap', 'capRound'],
  ['square', 'Square cap', 'capSquare'],
] as const
const DATES: Record<DateFormat, string> = { english: 'November 9, 2026', german: '9. November 2026', us: '11/09/2026', dotted: '09.11.2026', iso: '2026-11-09' }
const NUMBERINGS = { arabic: '1, 2, 3', upperRoman: 'I, II, III', lowerRoman: 'i, ii, iii' }
const HORIZONTAL: Record<Constraint, string> = { min: 'Left', max: 'Right', stretch: 'Left & right', center: 'Center', scale: 'Scale' }
const VERTICAL: Record<Constraint, string> = { min: 'Top', max: 'Bottom', stretch: 'Top & bottom', center: 'Center', scale: 'Scale' }
export function Properties({ editor }: { editor: Editor }) {
  const page = useEditor(editor, (e) => e.page)
  const isPage = useEditor(editor, (e) => e.snapshot.pages.includes(e.page))
  const mode = useEditor(editor, (e) => e.snapshot.colorMode)
  const overview = useEditor(editor, (e) => e.overview)
  const cropping = useEditor(editor, (e) => e.cropping)
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const selection = useEditor(editor, (e) => e.selection)
  const nodes = overview ? [] : selection.flatMap((id) => editor.nodes.get(id)?.node ?? [])

  const same = <T,>(get: (n: Node) => T | undefined) => {
    const values = nodes.map(get)
    return values.every((v) => v === values[0]) ? (values[0] ?? null) : null
  }
  const sameList = <T,>(get: (n: Node) => T[]) => {
    const [first] = nodes
    return first && sameOf(nodes, (n) => JSON.stringify(get(n))) !== null ? get(first) : null
  }
  const each = (cmd: (n: Node) => Command | undefined) => {
    editor.batch(() => {
      for (const n of nodes) {
        const c = cmd(n)
        if (c) editor.apply(c)
      }
    })
  }
  const frame = (key: 'x' | 'y' | 'w' | 'h') => (v: number) => {
    const b = bounds(nodes)
    const by = nodes.every((n) => n.keepRatio) && (key === 'w' || key === 'h') && b[key] ? v / b[key] : 1
    const t = { x: b.x, y: b.y, w: b.w * by, h: b.h * by, [key]: v }
    const sx = b.w ? t.w / b.w : 1
    const sy = b.h ? t.h / b.h : 1
    each((n) => ({ type: 'setFrame', id: n.id, x: t.x + (n.x - b.x) * sx, y: t.y + (n.y - b.y) * sy, w: b.w ? n.w * sx : t.w, h: b.h ? n.h * sy : t.h }))
  }

  const one = nodes.length === 1 ? nodes[0] : undefined
  const row = rowOf(editor)
  const [gap = null, ...gaps] = row?.gaps ?? []
  const rowGap = gap !== null && gaps.every((g) => Math.abs(g - gap) < 1e-6) ? gap : null
  const ids = snapshot.pages.map((p) => p.id)
  const picked = overview?.filter((id) => ids.includes(id)) ?? []
  const targets = isPage && picked.length ? picked : [page.id]
  const numbers = targets.map((id) => ids.indexOf(id) + 1)
  const setSection = (s: Partial<Numbers>) => page.section && editor.apply({ type: 'setSection', id: page.id, section: { ...page.section, ...s } })
  const sheets = targets.flatMap((id) => (id === page.id ? page : (snapshot.pages.find((p) => p.id === id) ?? [])))
  const master = sameOf(sheets, (p) => p.master ?? '')
  const setSheets = (props: PageProps) => editor.batch(() => sheets.forEach((p) => editor.apply({ type: 'setPage', id: p.id, ...props(p) })))
  const scope = scopeOf(snapshot, one?.activeModes)
  const parent = one && editor.nodes.get(one.id)?.parent
  const box = nodes.length ? bounds(nodes) : undefined
  const bindable = (prop: Prop, title: string, label: string, field: ReactNode) =>
    one ? (
      <Bindable editor={editor} id={one.id} prop={prop} title={title} label={label}>
        {field}
      </Bindable>
    ) : (
      field
    )
  const set = (props: Props) => each((n) => ({ type: 'set', id: n.id, ...props }))
  const linked = same((n) => n.keepRatio)
  const wrapped = nodes.some((n) => n.wrap !== 'none')
  const [layerMore, layerButton] = useMore('Layer options', 'Text wrap', wrapped)
  const canWrap = wrapped || [...editor.nodes.values()].some((e) => e.page?.id === page.id && e.node.kind === 'text' && !selection.includes(e.node.id))
  const open = nodes.length > 0 && nodes.every(isOpen)
  const [sectionMore, sectionButton] = useMore('Page options', 'Section numbering', page.section !== null)
  const [joinMore, joinButton] = useMore('Stroke options', open ? 'Cap and join' : 'Align and join', nodes.some((n) => n.join !== 'miter' || (open && n.cap !== 'none')))
  const painted = nodes.some((n) => n.kind !== 'group')
  const paint = (props: Props) => each((n) => (n.kind === 'group' ? undefined : { type: 'set', id: n.id, ...props }))
  const sided = nodes.length > 0 && nodes.every(rounded)
  const plain = painted && nodes.every((n) => n.kind !== 'group')
  const strokes = plain ? sameList((n) => n.strokes) : null
  const line = one && ends(one)
  const length = line && Math.hypot(line[1].x - line[0].x, line[1].y - line[0].y)
  const angle = line && (Math.atan2(line[0].y - line[1].y, line[1].x - line[0].x) * 180) / Math.PI
  const setLine = (length: number, degrees: number) => {
    if (!one || !line) return
    const [a] = line
    const r = (degrees * Math.PI) / 180
    editor.apply({ type: 'setPath', id: one.id, path: [0, a.x, a.y, 1, a.x + length * Math.cos(r), a.y - length * Math.sin(r)] })
  }

  const texts = nodes.length > 0 && nodes.every((n) => n.kind === 'text')
  const cells = texts && nodes.every((n) => !!n.cell)
  const table = nodes.some((n) => n.kind === 'frame' && !!n.table)
  const fills = plain ? sameList((n) => n.fills) : null
  const fill = painted && (
    <PaintList
      editor={editor}
      title={texts ? 'Text color' : 'Fill'}
      paints={fills}
      ppi={one?.ppi}
      image={one?.id}
      images={snapshot.images}
      added={solid(neutral(texts ? 'black' : 'gray', mode))}
      mode={mode}
      scope={scope}
      onChange={(fills) => paint({ fills })}>
      {mode === 'cmyk' && !!fills?.length && (
        <Check label="Overprint fill" value={same((n) => n.overprintFill)} set={(overprintFill) => set({ overprintFill })} />
      )}
    </PaintList>
  )

  const heading = cropping === one?.id ? 'Crop' : one ? one.name : nodes.length ? `${nodes.length} ${cells ? 'cells' : 'layers'}` : overview ? 'Pages' : 'Document'
  return (
    <aside
      className="panel properties"
      aria-label="Properties"
      onPointerDown={editor.gesture}
    >
      <header className="panel-header">
        {one ? <KindIcon node={one} /> : <Icon name={cells ? 'table' : nodes.length ? 'layers' : 'doc'} />}
        <h2 title={heading}>{heading}</h2>
        {one && cropping === one.id && <Button variant="secondary" onClick={() => editor.set({ cropping: null })}>Done</Button>}
        {one?.overrideOf && (
          <>
            <span className="override-note">Overrides master</span>
            <Button variant="secondary" label="Reset to master" onClick={() => editor.apply({ type: 'resetToMaster', ids: [one.id] })}>
              Reset
            </Button>
          </>
        )}
        {box && combinable(editor) && (
          <div role="toolbar" aria-label="Boolean" className="booleans">
            {BOOLEANS.map(([op, title, icon]) => (
              <Button key={op} variant="icon" action={title} onClick={() => combine(editor, op)} icon={icon} />
            ))}
          </div>
        )}
      </header>
      {!box && <DocumentSection editor={editor} pagesOnly={!!overview} />}
      {!box && (
        <Section
          title={isPage ? (targets.length > 1 ? `Pages ${numbers.toSorted((a, b) => a - b).map((n) => snapshot.labels[n - 1]).join(', ')}` : pageName(snapshot, page.id)!) : 'Master'}
          actions={
            <>
              {isPage && page.detached.length > 0 && (
                <Button
                  variant="icon"
                  label="Reset overrides"
                  onClick={() => editor.apply({ type: 'resetToMaster', ids: [page.id] })}
                  icon="reset"
                />
              )}
              {isPage &&
                targets.length === 1 &&
                snapshot.pages.some((p) => p.width !== page.width || p.height !== page.height || p.bleed !== page.bleed) && (
                  <Button
                    variant="icon"
                    label="Apply size to all pages"
                    onClick={() => editor.batch(() => snapshot.pages.forEach((p) => editor.apply({ type: 'setPage', id: p.id, width: page.width, height: page.height, bleed: page.bleed })))}
                    icon="pages"
                  />
                )}
              {isPage && targets.length === 1 && sectionButton}
            </>
          }
        >
          <FormatRow sheets={sheets} each={setSheets} />
          <div className="grid">
            {(['width', 'height', 'bleed'] as const).map((k) => (
              <Field
                key={k}
                label={k === 'bleed' ? 'Bleed' : k === 'width' ? 'W' : 'H'}
                value={sameOf(sheets, (p) => p[k])}
                min={k === 'bleed' ? 0 : 1}
                max={k === 'bleed' ? 100 * MM : 14400}
                unit="length"
                onCommit={(v) => setSheets(() => ({ [k]: v }))}
              />
            ))}
            {isPage && (
              <Select
                label="Master"
                prefix="Master"
                value={master}
                options={Object.fromEntries([['', 'None'] as const, ...snapshot.masters.map((m) => [m.id, m.name] as const)])}
                onChange={(m) => editor.batch(() => targets.forEach((id) => editor.apply({ type: 'useMaster', page: id, master: m || null })))}
              />
            )}
            <ModeSelects editor={editor} id={page.id} own={page.modes} inherited={{}} />
          </div>
          {isPage && targets.length === 1 && (
            sectionMore && (
              <>
              <Check label="Start section" value={page.section !== null} set={(on) => editor.apply({ type: 'setSection', id: page.id, section: on ? { start: numbers[0] ?? 1, style: 'arabic', prefix: '' } : null })} />
              {page.section && (
                <div className="grid">
                  <Field label="Start" title="Section starts at" unit="" int min={1} max={page.section.style === 'arabic' ? 9999 : 3999} value={page.section.start} onCommit={(start) => setSection({ start })} />
                  <Select label="Numbering" prefix="Numbers" value={page.section.style} options={NUMBERINGS} onChange={(style) => setSection({ style })} />
                  <label className="field">
                    <span className="field-label">Prefix</span>
                    <NameInput label="Prefix" value={page.section.prefix} blank onCommit={(prefix) => setSection({ prefix })} />
                  </label>
                </div>
              )}
              </>
            )
          )}
        </Section>
      )}
      {!box && <GridSection editor={editor} sheets={sheets} all={isPage && targets.length === 1 ? snapshot.pages : []} />}
      {box && !cells && (
        <Section
          title="Layout"
          actions={
            !line && (
              <Button variant="icon" label="Keep aspect ratio" aria-pressed={linked ?? 'mixed'} onClick={() => set({ keepRatio: !linked })} icon={linked ? 'ratio' : 'unlink'} />
            )
          }
        >
          {!nodes.every((n) => flows(editor, n)) && (
            <AlignBar editor={editor}>
              {row && (
                <Field
                  label="Gap"
                  title={row.axis === 'x' ? 'Horizontal spacing' : 'Vertical spacing'}
                  unit="length"
                  value={rowGap}
                  onCommit={(v) => setGap(editor, row, v)}
                />
              )}
            </AlignBar>
          )}
          <div className="grid">
            <Field label="X" min={-Infinity} value={box.x} unit="length" onCommit={frame('x')} />
            <Field label="Y" min={-Infinity} value={box.y} unit="length" onCommit={frame('y')} />
            {line ? (
              <>
                <Field label="L" title="Length" value={length!} unit="length" onCommit={(v) => setLine(v, angle!)} />
                <Field label={<Icon name="angle" />} title="Angle" min={-Infinity} value={angle!} unit="°" onCommit={(v) => setLine(length!, v)} />
              </>
            ) : (
              <>
                {bindable('w', 'W', 'W', <Field label="W" value={box.w} unit="length" onCommit={frame('w')} />)}
                {bindable('h', 'H', 'H', <Field label="H" value={box.h} unit="length" onCommit={frame('h')} />)}
                <Field
                  label={<Icon name="angle" />}
                  title="Rotation"
                  unit="°"
                  min={-Infinity}
                  reset={0}
                  value={same(turnOf)}
                  onCommit={(v) =>
                    editor.batch(() => {
                      for (const n of nodes) {
                        if (n.kind !== 'group') editor.apply({ type: 'set', id: n.id, rotation: ((v % 360) + 360) % 360 })
                        else {
                          const b = editor.shown(n)
                          editor.turn([n], v - (turnOf(n) ?? 0), { x: b.x + b.w / 2, y: b.y + b.h / 2 })
                        }
                      }
                    })
                  }
                />
              </>
            )}
            {sided && !table && (
              bindable(
                'radius',
                'Corner radius',
                'R',
                <Field
                  label={<Icon name="radius" />}
                  title="Corner radius"
                  unit="length"
                  reset={0}
                  value={same((n) => (rounded(n) ? (radiusOf(n) ?? undefined) : 0))}
                  onCommit={(radius) => set({ radius, corners: [] })}
                />,
              )
            )}
          </div>
          {one?.kind === 'frame' && !table && <Check label="Clip content" value={one.clip} set={(clip) => set({ clip })} />}
          {one && <Sizing editor={editor} node={one} set={set} />}
          {one && parent?.kind === 'frame' && parent.direction !== 'none' && (
            <Check label="Absolute position" value={one.absolute} set={(absolute) => set({ absolute })} />
          )}
          {one && parent?.kind === 'frame' && !flows(editor, one) && (
            <Group title="Constraints">
              {(['horizontal', 'vertical'] as const).map((axis) => (
                <Select
                  key={axis}
                  label={`${axis === 'horizontal' ? 'Horizontal' : 'Vertical'} constraint`}
                  prefix={<Icon name={axis === 'horizontal' ? 'autoWidth' : 'autoHeight'} />}
                  value={one.constraints[axis]}
                  options={axis === 'horizontal' ? HORIZONTAL : VERTICAL}
                  onChange={(k) => set({ constraints: { ...one.constraints, [axis]: k } })}
                />
              ))}
            </Group>
          )}
          {one?.kind === 'group' && one.children.length > 1 && <AlignBar editor={editor} inside={one.children} />}
        </Section>
      )}
      {box && <TableSection editor={editor} nodes={nodes} />}
      {one?.kind === 'shape' && (one.shape === 'ellipse' || one.shape === 'polygon' || one.shape === 'star') && (
        <Section title="Shape">
          <div className="grid">
            {(one.shape === 'polygon' || one.shape === 'star') && (
              <Field label="Points" title="Points" unit="" int min={3} max={60} value={one.count} onCommit={(count) => set({ count })} />
            )}
            {one.shape === 'star' && (
              <Field label="Inner" title="Inner radius" unit="%" digits={1} min={1} max={100} value={one.ratio * 100} onCommit={(v) => set({ ratio: v / 100 })} />
            )}
            {one.shape === 'ellipse' && (
              <>
                <Field label="Start" title="Arc start" unit="°" min={-Infinity} reset={0} value={one.start} onCommit={(v) => set({ start: ((v % 360) + 360) % 360 })} />
                <Field label="Sweep" title="Arc sweep" unit="°" max={360} reset={360} value={one.sweep * 360} onCommit={(v) => set({ sweep: v / 360 })} />
                <Field label="Inner" title="Inner radius" unit="%" digits={1} max={100} reset={0} value={one.inner * 100} onCommit={(v) => set({ inner: v / 100 })} />
              </>
            )}
          </div>
        </Section>
      )}
      {texts && <TextSection editor={editor} nodes={nodes} />}
      {texts && fill}
      {texts && <TextFrameSection editor={editor} nodes={nodes} set={set} />}
      {texts && one && !cells && <ContentsSection editor={editor} node={one as TextNode} />}
      {one?.kind === 'frame' && !table && <AutoLayout editor={editor} node={one} set={set} />}
      {box && (
        <Section
          title="Layer"
          actions={canWrap && layerButton}
        >
          <div className="grid">
            {bindable(
              'opacity',
              'Opacity',
              'Opacity',
              <Field label={<Icon name="opacity" />} title="Opacity" unit="%" digits={1} max={100} value={same((n) => n.opacity * 100)} onCommit={(v) => set({ opacity: v / 100 })} />,
            )}
            <Select label="Blend mode" value={same((n) => n.blend)} options={BLENDS} breaks={BLEND_GROUPS} onChange={(blend) => set({ blend })} />
            {one?.anchored && (
              <>
                <Segmented label="Anchoring" text value={one.anchored} options={ANCHORINGS} onChange={(anchored) => set({ anchored })} />
                <Button variant="secondary" onClick={() => editor.apply({ type: 'unanchor', id: one.id })}>
                  Release anchor
                </Button>
              </>
            )}
            {one?.kind === 'frame' && (
              <ModeSelects editor={editor} id={one.id} own={one.modes} inherited={editor.nodes.get(one.id)?.parent?.activeModes ?? page.modes} />
            )}
          </div>
          {layerMore && canWrap && (
            <>
              <div className="grid">
                <Select label="Text wrap" prefix="Wrap" value={same((n) => n.wrap)} options={WRAPS} onChange={(wrap) => set({ wrap })} />
                {wrapped && (
                  <Field
                    label="Offset"
                    title="Text wrap offset"
                    unit="length"
                    value={same((n) => (n.wrapOffsetX === n.wrapOffsetY ? n.wrapOffsetX : undefined))}
                    onCommit={(v) => set({ wrapOffsetX: Math.max(0, v), wrapOffsetY: Math.max(0, v) })}
                  />
                )}
              </div>
              {nodes.some((n) => n.wrap !== 'none' && !textBelow(editor, n)) && <p className="empty">Only text frames below it in the layers wrap around it</p>}
            </>
          )}
        </Section>
      )}
      {!texts && fill}
      {painted && (
        <PaintList
          editor={editor}
          title="Stroke"
          actions={
            !!strokes?.length && (
              <>
                {sided && (
                  <SidesToggle
                    what="stroke"
                    pressed={same((n) => !!n.strokeSides.length)}
                    onClick={() => set({ strokeSides: same((n) => !!n.strokeSides.length) ? [] : Array(4).fill(one?.strokeWeight ?? 1) })}
                  />
                )}
                {joinButton}
              </>
            )
          }
          paints={strokes} added={solid(neutral('black', mode))} mode={mode} scope={scope} onChange={(strokes) => paint({ strokes })}>
          {!!strokes?.length && (
            <div className="grid">
              {bindable(
                'strokeWeight',
                'Stroke weight',
                'Weight',
                <Field label={<Icon name="strokeWeight" />} title="Stroke weight" unit="pt" value={same((n) => n.strokeWeight)} onCommit={(v) => set({ strokeWeight: v })} />,
              )}
              {nodes.every((n) => n.kind !== 'text') ? (
                <Select label="Line style" value={same((n) => n.lineStyle)} options={LINE_STYLES} onChange={(lineStyle) => set({ lineStyle })} />
              ) : (
                <span />
              )}
              {open && (
                <>
                  <Select label="Start point" prefix="Start" value={same((n) => (n.arrowStart ? 'arrow' : 'none'))} options={ARROWS.start} onChange={(v) => set({ arrowStart: v === 'arrow' })} />
                  <Select label="End point" prefix="End" value={same((n) => (n.arrowEnd ? 'arrow' : 'none'))} options={ARROWS.end} onChange={(v) => set({ arrowEnd: v === 'arrow' })} />
                </>
              )}
              {sided && one?.strokeSides.length === 4 &&
                SIDES.map(([side, icon], i) => (
                  <Field
                    key={side}
                    label={<Icon name={icon} />}
                    title={`${side} stroke`}
                    unit="pt"
                    value={one.strokeSides[i] ?? null}
                    onCommit={(v) => set({ strokeSides: one.strokeSides.map((w, j) => (j === i ? v : w)) })}
                  />
                ))}
              {mode === 'cmyk' && <Check label="Overprint stroke" value={same((n) => n.overprintStroke)} set={(overprintStroke) => set({ overprintStroke })} />}
            </div>
          )}
          {!!strokes?.length && (
            joinMore && (
              <div className="grid">
                {open ? (
                  <Segmented label="Stroke cap" value={same((n) => n.cap)} options={CAPS} onChange={(cap) => set({ cap })} />
                ) : (
                  !nodes.some(isOpen) && <Segmented label="Stroke position" value={same((n) => n.strokeAlign)} options={STROKE_ALIGNS} onChange={(strokeAlign) => set({ strokeAlign })} />
                )}
                <Segmented label="Stroke join" value={same((n) => n.join)} options={JOINS} onChange={(join) => set({ join })} />
              </div>
            )
          )}
        </PaintList>
      )}
      {box && <EffectList effects={sameList((n) => n.effects)} mode={mode} scope={scope} onChange={(effects) => set({ effects })} />}
    </aside>
  )
}

function textBelow(editor: Editor, n: Node) {
  const page = editor.nodes.get(n.id)?.page
  for (const [id, e] of editor.nodes) {
    if (id === n.id) return false
    if (e.page === page && e.node.kind === 'text') return true
  }
  return false
}

function DocumentSection({ editor, pagesOnly }: { editor: Editor; pagesOnly: boolean }) {
  const { facingPages, colorMode, profile, dateFormat, linkImages } = useEditor(editor, (e) => e.snapshot)
  const color = <ColorModeSelect value={colorMode} onChange={(colorMode) => editor.apply({ type: 'setDocument', colorMode })} />
  return (
    <section className="section" aria-label="Document">
      <div className="section-body">
        <Check label="Facing pages" value={facingPages} set={(facingPages) => editor.apply({ type: 'setDocument', facingPages })} />
        {!pagesOnly && canLink && <Check label="Link placed images" value={linkImages} set={(linkImages) => editor.apply({ type: 'setDocument', linkImages })} />}
        {pagesOnly ? null : colorMode === 'rgb' ? (
          color
        ) : (
          <div className="grid">
            {color}
            <Select<string>
              label="Profile"
              value={profile === null ? 'fogra' : 'own'}
              options={{ fogra: 'FOGRA51', ...(profile !== null && { own: profile || 'Uploaded' }), upload: 'Upload ICC…' }}
              breaks={[profile === null ? 'fogra' : 'own']}
              onChange={(v) => (v === 'upload' ? pickProfile(editor) : v === 'fogra' && editor.setProfile(null))}
            />
          </div>
        )}
        {!pagesOnly && <Select label="Date format" prefix="Date" value={dateFormat} options={DATES} onChange={(dateFormat) => editor.apply({ type: 'setDocument', dateFormat })} />}
      </div>
    </section>
  )
}

const GRIDS: Record<Grid['kind'], string> = { columns: 'Columns', rows: 'Rows', grid: 'Grid' }

function GridSection({ editor, sheets, all }: { editor: Editor; sheets: Page[]; all: Page[] }) {
  const key = (p: Page) => JSON.stringify(p.grids)
  const shared = sameOf(sheets, key)
  const grids = shared === null ? null : (sheets[0]?.grids ?? null)
  const setGrids = (grids: Grid[], to = sheets) => editor.batch(() => to.forEach((p) => editor.apply({ type: 'setGrids', id: p.id, grids })))
  const [keys, without] = useRowKeys(grids ?? [])
  const fresh: Grid = { kind: 'columns', count: 2, gutter: 5 * MM, margin: 15 * MM, size: 5 * MM }
  const [presets, setPresets] = useState<{ at: DOMRect; remove?: boolean } | null>(null)
  const saved = useSettings().gridPresets
  const add = (more: Grid[]) => setGrids([...(grids ?? []), ...more])
  const items: (Item | null)[] = presets?.remove
    ? saved.map((p) => ({ label: p.name, run: () => setSettings({ gridPresets: saved.filter((q) => q !== p) }), danger: true }))
    : [
        ...GRID_PRESETS.map(([name, kinds]) => {
          const more = kinds.map(([kind, count]): Grid => ({ ...fresh, kind, count, gutter: (count > 6 ? 4 : 5) * MM }))
          return { label: name ?? describe(more), run: () => add(more) }
        }),
        null,
        ...saved.map((p) => ({ label: p.name, run: () => add(p.grids) })),
        ...(saved.length ? [null] : []),
        { label: 'Save grids as preset', run: () => {
            const name = describe(grids!)
            setSettings({ gridPresets: [...saved.filter((p) => p.name !== name), { name, grids: grids! }] })
          }, disabled: !grids?.length },
        ...(saved.length ? [{ label: 'Delete preset', run: () => setTimeout(() => setPresets({ ...presets!, remove: true })), keys: '›' }] : []),
      ]
  return (
    <Section
      title="Layout grids"
      onAdd={(e) => setPresets({ at: e.currentTarget.getBoundingClientRect() })}
      actions={
        <>
          {grids && all.some((p) => key(p) !== shared) && (
            <Button variant="icon" label="Apply grids to all pages" onClick={() => setGrids(grids, all)} icon="pages" />
          )}
          {presets &&
            createPortal(
              <ContextMenu
                anchor={() => presets.at}
                side="bottom"
                label={presets.remove ? 'Delete preset' : 'Add layout grid'}
                onClose={() => setPresets(null)}
                items={items}
              />,
              document.body,
            )}
        </>
      }
    >
      {!grids && <p className="empty" title="Adding one replaces them on all pages">Mixed</p>}
      {grids && grids.length > 0 && (
        <ul className="rows">
          {grids.map((g, i) => {
            const set = (next: Partial<Grid>) => setGrids(grids.map((h, j) => (j === i ? { ...g, ...next } : h)))
            return (
              <li key={keys[i]} className="paint">
                <div className="row">
                  <Select label="Grid type" value={g.kind} options={GRIDS} onChange={(kind) => set({ kind })} />
                  <Button variant="icon" label="Remove grid" onClick={() => setGrids(without(i))} icon="minus" />
                </div>
                <div className="grid">
                  {g.kind === 'grid' ? (
                    <Field label="Size" title="Cell size" unit="length" min={1} value={g.size} onCommit={(size) => set({ size })} />
                  ) : (
                    <GridFields what={GRIDS[g.kind]} named g={g} set={set} />
                  )}
                </div>
              </li>
            )
          })}
        </ul>
      )}
    </Section>
  )
}

const GRID_PRESETS: [string | null, [Grid['kind'], number][]][] = [
  ['1 column', [['columns', 1]]],
  ['2 columns', [['columns', 2]]],
  ['3 columns', [['columns', 3]]],
  ['4 columns', [['columns', 4]]],
  ['12 columns', [['columns', 12]]],
  ['3 × 3 modules', [['columns', 3], ['rows', 3]]],
  ['6 × 6 modules', [['columns', 6], ['rows', 6]]],
  [null, [['grid', 1]]],
]

const describe = (grids: Grid[]) =>
  grids
    .map((g) => (g.kind === 'grid' ? `${length(g.size)} grid` : `${g.count} ${g.count === 1 ? g.kind.slice(0, -1) : g.kind}, ${length(g.gutter)} gutter, ${length(g.margin)} margin`))
    .join(' + ')

type PageProps = (p: Page) => Partial<Pick<Page, 'width' | 'height' | 'bleed'>> & { scale?: boolean }

function FormatRow({ sheets, each }: { sheets: Page[]; each: (props: PageProps) => void }) {
  const w = sameOf(sheets, (p) => p.width)
  const h = sameOf(sheets, (p) => p.height)
  const landscape = w !== null && h !== null ? w > h : null
  const format =
    w !== null && h !== null ? formatOf(w, h) : 'Custom'
  const orient = (wide: boolean) => each((p) => (p.width > p.height === wide ? {} : { width: p.height, height: p.width }))
  return (
      <div className="grid">
        <Select
          label="Format"
          prefix="Format"
          value={format}
          options={Object.fromEntries([...FORMATS.map(([n]) => [n, n] as const), ...(format === 'Custom' ? [['Custom', 'Custom'] as const] : [])])}
          onChange={(n) => {
            const [, a, b] = FORMATS.find(([f]) => f === n) ?? []
            if (!a || !b) return
            const [width, height] = landscape ? [b, a] : [a, b]
            each(() => ({ width: width * MM, height: height * MM, scale: true }))
          }}
        />
        <Segmented
          label="Orientation"
          value={landscape === null ? null : landscape ? 'landscape' : 'portrait'}
          options={ORIENTATIONS}
          onChange={(o) => orient(o === 'landscape')}
        />
      </div>
  )
}

function AlignBar({ editor, inside, children }: { editor: Editor; inside?: Node[]; children?: ReactNode }) {
  const n = inside?.length ?? editor.selection.length
  const button = ([how, title, icon]: (typeof ALIGNS)[number]) => (
    <Button
      key={how}
      variant="icon"
      label={title}
      tip={inside ? `${title} inside the group` : n > 1 ? title : `${title} to the ${frameOf(editor, editor.selection[0]) ? 'frame' : 'page'}`}
      action={inside ? undefined : title}
      onClick={() => align(editor, how, inside)}
      icon={icon}
    />
  )
  const spread = !inside && n >= 3
  const bar = (
    <div role="toolbar" aria-label={inside ? 'Align inside' : 'Align'} className="align">
      {ALIGNS.slice(0, 6).map(button)}
    </div>
  )
  if (inside)
    return (
      <div role="group" aria-label="Inside the group" className="options-group">
        <header>
          <h4>Inside the group</h4>
        </header>
        {bar}
      </div>
    )
  return (
    <>
      {bar}
      {(spread || children) && (
        <div role="toolbar" aria-label="Distribute" className="align">
          {spread && ALIGNS.slice(6).map(button)}
          {children}
        </div>
      )}
    </>
  )
}
