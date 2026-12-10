import { Field, Group, RadioGroup, Section, Segmented, Select, Sides, useSides } from './controls'
import type { Editor } from './editor'
import { Icon } from './icons'
import type { Layout, Node, Props, Size } from './model'
import { Bindable } from './Variables'

const SPOTS = ['start', 'center', 'end'] as const
const ROWS = ['top', 'center', 'bottom']
const COLUMNS = ['left', 'center', 'right']
const CELLS = ROWS.flatMap((_, r) => COLUMNS.map((_, c) => [r, c] as const))
const SPACING = { packed: 'Fixed', spaceBetween: 'Space between' }
const PADDING = ['paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft'] as const

const SIZES: Record<Size, string> = { fixed: 'Fixed', hug: 'Hug', fill: 'Fill' }
const DIRECTIONS = [
  ['horizontal', 'Horizontal layout', 'arrowRight'],
  ['vertical', 'Vertical layout', 'arrowDown'],
] as const

export function flows(editor: Editor, node: Node) {
  const parent = editor.nodes.get(node.id)?.parent
  return parent?.kind === 'frame' && parent.direction !== 'none' && !node.absolute
}

export function Sizing({ editor, node, set }: { editor: Editor; node: Node; set: (p: Props) => void }) {
  const fills = flows(editor, node)
  const hugs = (node.kind === 'frame' && node.direction !== 'none') || (node.kind === 'text' && fills)
  if (!hugs && !fills) return null
  const sizes = Object.fromEntries(Object.entries(SIZES).filter(([s]) => s === 'fixed' || (s === 'hug' ? hugs : fills))) as Record<Size, string>
  const selects = (['horizontal', 'vertical'] as const).map((axis) => (
    <Select
      key={axis}
      label={`${axis === 'horizontal' ? 'Width' : 'Height'} sizing`}
      prefix={<Icon name={axis === 'horizontal' ? 'autoWidth' : 'autoHeight'} />}
      value={node.sizing[axis]}
      options={sizes}
      onChange={(s) => set({ sizing: { ...node.sizing, [axis]: s } })}
    />
  ))
  return <Group title="Resizing">{selects}</Group>
}

export function AutoLayout({ editor, node, set }: { editor: Editor; node: Node & Layout; set: (p: Props) => void }) {
  const padding = PADDING.map((p) => node[p])
  const [each, toggle] = useSides('padding', node.id, padding, PADDING.some((p) => node.bindings[p]))
  if (node.direction === 'none') return <Section title="Auto layout" onAdd={() => editor.apply({ type: 'autoLayout', ids: [node.id] })} />
  const sides = (
    <Sides
      what="padding"
      values={padding}
      each={each}
      renderField={(side, field) => (
        <Bindable editor={editor} id={node.id} prop={`padding${side}`} title={`${side} padding`} label={side}>
          {field}
        </Bindable>
      )}
      set={(v) => set(Object.fromEntries(PADDING.map((p, i) => [p, Math.max(0, v[i] ?? 0)])))}
    />
  )
  const horizontal = node.direction === 'horizontal'
  const between = node.alignMain === 'spaceBetween'
  const align = (r: number, c: number) => {
    const [main, cross] = horizontal ? [c, r] : [r, c]
    set({ alignMain: between ? 'spaceBetween' : SPOTS[main], alignCross: SPOTS[cross] })
  }
  return (
    <Section
      title="Auto layout"
      actions={
        <>
          {toggle}
          <button type="button" className="icon-button" aria-label="Remove auto layout" title="Remove auto layout" data-action="Remove auto layout" onClick={() => set({ direction: 'none' })}>
            <Icon name="minus" />
          </button>
        </>
      }
    >
      <div className="grid">
        <Segmented label="Direction" value={node.direction} options={DIRECTIONS} onChange={(direction) => set({ direction })} />
        {!each && sides}
      </div>
      <div className="auto-layout">
        <RadioGroup
          label="Alignment"
          className="align-grid"
          columns={3}
          items={CELLS}
          checked={([r, c]) => {
            const [main, cross] = horizontal ? [c, r] : [r, c]
            return SPOTS[cross] === node.alignCross && (between ? main === 0 : SPOTS[main] === node.alignMain)
          }}
        >
          {(radio) =>
            CELLS.map((cell) => {
              const [r, c] = cell
              const name = `Align ${ROWS[r]} ${COLUMNS[c]}`
              return <button key={name} type="button" {...radio(cell)} aria-label={name} title={name} onClick={() => align(r, c)} />
            })
          }
        </RadioGroup>
        <div className="auto-layout-gap">
          <Bindable editor={editor} id={node.id} prop="gap" title="Gap" label="Gap">
            <Field label="Gap" unit="length" min={-Infinity} reset={0} value={node.gap} onCommit={(gap) => set({ gap })} />
          </Bindable>
          <Select
            label="Spacing mode"
            prefix="Spacing"
            value={between ? 'spaceBetween' : 'packed'}
            options={SPACING}
            onChange={(v) => set({ alignMain: v === 'spaceBetween' ? 'spaceBetween' : 'start' })}
          />
        </div>
      </div>
      {each && <div className="grid">{sides}</div>}
    </Section>
  )
}
