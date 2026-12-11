import { useRef, useState } from 'react'
import { useEditor, type Editor, type Shape, type Tool } from './editor'
import { Icon, type IconName } from './icons'
import { smooth } from './vector'
import { Button, Keys, Menu, MenuItem } from './controls'
import type { ActionId } from './commands'
import { keysFor } from './keys'

type Entry = { tool: Tool; label: string; action?: ActionId; icon: IconName }

const SHAPES: (Entry & { tool: Shape; action: ActionId })[] = [
  { tool: 'rect', label: 'Rectangle', action: 'rectangleTool', icon: 'rect' },
  { tool: 'line', label: 'Line', action: 'lineTool', icon: 'line' },
  { tool: 'ellipse', label: 'Ellipse', action: 'ellipseTool', icon: 'ellipse' },
  { tool: 'polygon', label: 'Polygon', action: 'polygonTool', icon: 'polygon' },
  { tool: 'star', label: 'Star', action: 'starTool', icon: 'star' },
]
const POINTS = [
  { mode: 'move', label: 'Move point', key: 'V', icon: 'move' },
  { mode: 'add', label: 'Add point', key: 'P', icon: 'addPoint' },
  { mode: 'delete', label: 'Delete point', key: '-', icon: 'deletePoint' },
  { mode: 'fill', label: 'Fill area', key: 'B', icon: 'bucket' },
] as const
const MOVE: Entry = { tool: 'move', label: 'Move', action: 'moveTool', icon: 'move' }
const FRAME: Entry = { tool: 'frame', label: 'Frame', action: 'frameTool', icon: 'frame' }
const PEN: Entry = { tool: 'pen', label: 'Pen', action: 'penTool', icon: 'pen' }
const TEXT: Entry = { tool: 'text', label: 'Text', action: 'textTool', icon: 'text' }
const TABLE: Entry = { tool: 'table', label: 'Table', icon: 'table' }
const EYEDROPPER: Entry = { tool: 'eyedropper', label: 'Eyedropper', action: 'eyedropper', icon: 'eyedropper' }

function ToolButton({ entry, active, editor }: { entry: Entry; active: Tool; editor: Editor }) {
  const { tool, label, action, icon } = entry
  return (
    <Button
      variant="tool"
      aria-pressed={active === tool}
      label={label}
      action={action}
      onClick={() => editor.setTool(tool)}
      icon={icon}
    />
  )
}

export function Toolbar({ editor, onPlaceImage }: { editor: Editor; onPlaceImage: () => void }) {
  const active = useEditor(editor, (e) => e.tool)
  const [last, setLast] = useState<Shape>('rect')
  const [open, setOpen] = useState(false)
  const group = useRef<HTMLDivElement>(null)
  const current = SHAPES.find((s) => s.tool === active)
  if (current && current.tool !== last) setLast(current.tool)
  const shape = current ?? SHAPES.find((s) => s.tool === last)!
  const vector = useEditor(editor, (e) => e.vector)
  const placing = useEditor(editor, (e) => e.placing.length > 0)

  if (vector) {
    return (
      <div className="toolbar" role="toolbar" aria-label="Path tools">
        {POINTS.map(({ mode, label, key, icon }) => (
          <Button
            key={mode}
            variant="tool"
            aria-pressed={vector.mode === mode}
            label={label}
            tip={`${label} (${key})`}
            onClick={() => editor.set({ vector: { ...vector, mode } })}
            icon={icon}
          />
        ))}
        {([['Smooth point', 'smooth', true], ['Corner point', 'corner', false]] as const).map(([label, icon, on]) => (
          <Button
            key={icon}
            variant="tool"
            label={label}
            tip={`${label} (Ctrl click a point)`}
            disabled={!vector.at.length}
            onClick={() => editor.setKnots(vector.at.reduce((cs, at) => smooth(cs, at, on), editor.knots()), vector.at)}
            icon={icon}
          />
        ))}
        <Button variant="secondary" onClick={() => editor.set({ vector: null })}>
          Done
        </Button>
      </div>
    )
  }

  return (
    <div className="toolbar" role="toolbar" aria-label="Tools">
      <ToolButton entry={MOVE} active={active} editor={editor} />
      <ToolButton entry={FRAME} active={active} editor={editor} />
      <div
        ref={group}
        className="tool-group"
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
        <ToolButton entry={shape} active={active} editor={editor} />
        <Button
          className="tool-more"
          label="Shape tools"
          aria-haspopup="menu"
          aria-expanded={open}
          onClick={() => setOpen((o) => !o)}
          icon="chevron"
        />
        {open && (
          <Menu anchor={() => group.current!.getBoundingClientRect()} side="top" className="shapes" label="Shape tools">
            {SHAPES.map(({ tool, label, action, icon }) => (
              <MenuItem
                key={tool}
                checked={shape.tool === tool}
                onClick={() => {
                  editor.setTool(tool)
                  setOpen(false)
                }}
              >
                <span>{shape.tool === tool && <Icon name="check" />}</span>
                <Icon name={icon} />
                <span>{label}</span>
                <Keys keys={keysFor(action)} />
              </MenuItem>
            ))}
          </Menu>
        )}
      </div>
      <ToolButton entry={PEN} active={active} editor={editor} />
      <ToolButton entry={TEXT} active={active} editor={editor} />
      <ToolButton entry={TABLE} active={active} editor={editor} />
      <ToolButton entry={EYEDROPPER} active={active} editor={editor} />
      <Button variant="tool" aria-pressed={placing} action="placeImage" onClick={onPlaceImage} icon="image" />
    </div>
  )
}
