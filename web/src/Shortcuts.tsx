import { useState } from 'react'
import { ACTION_LIST, type Action } from './commands'
import { comboOf, keeperOf, keysOf } from './keys'
import { Button, Keys } from './controls'
import { length, nudgeStep, setSettings, settings, useSettings } from './settings'
import './Shortcuts.css'

const gestures = (): Record<string, [string, string][]> => ({
  Canvas: [
    ['Ctrl click', 'Select a layer inside a group'],
    ['Ctrl Shift click', 'Override a master layer on this page'],
    ['Double-click', 'Edit a text or enter a group'],
    ['Alt drag', 'Resize from the center'],
    ['Space drag', 'Pan the view'],
    ['Ctrl wheel', 'Zoom the view'],
    ['Ctrl drag', 'Move without snapping'],
    ['Shift drag', 'Move along one axis'],
    ['Drag beside a corner', 'Rotate, with Shift in steps of 15°'],
    ['Enter', 'Edit the points of the selected shape'],
    ['Ctrl V', 'Paste text from outside as a new text layer'],
    ['Alt', 'Show the distances to the layer under the pointer'],
    ['← → ↑ ↓', `Nudge by ${length(nudgeStep(false), 2)}, with Shift by ${length(nudgeStep(true), 2)}`],
    ['Drag from a ruler', 'Add a guide; Del or dragging it back removes it'],
  ],
  Text: [
    ['Enter', 'Edit the selected text'],
    ['Esc', 'Stop editing the text'],
    ['Click an in-port, then a frame', 'Thread the frame in before it'],
    ['Double-click a port', 'Unthread a text frame'],
    ['lorem Tab', 'Insert placeholder text, lorem50 for 50 words'],
  ],
  Layers: [
    ['↑ ↓', 'Select the previous or next layer'],
    ['Shift ↑ ↓', 'Add the previous or next layer to the selection'],
    ['← →', 'Close or open a group'],
    ['Enter', 'Select the children'],
    ['Shift Enter', 'Select the parent'],
    ['Tab', 'Select the next sibling'],
    ['Shift Tab', 'Select the previous sibling'],
  ],
  Pages: [
    ['Alt ← →', 'Move the page in the overview'],
    ['Double-click a master', 'Edit the master'],
  ],
  Fields: [
    ['Drag the label', 'Change the value'],
    ['Double-click the label', 'Reset to the default'],
    ['↑ ↓', 'Step by 1, with Shift by 10, with Alt by 0.1'],
    ['Alt ↑ ↓ in a fill or stroke', 'Move it above or below the next one'],
    ['118/2', 'Type a sum; Enter calculates it'],
    ['12pt', 'Type a unit; Enter converts it'],
  ],
})
const groupsOf = (all = gestures()) =>
  ['Canvas', 'Tools', 'Edit', 'Arrange', 'Align', 'Text', 'Layers', 'Pages', 'View', 'Fields', 'File'].map((g) => [g, [...ACTION_LIST.filter((a) => a.group === g && a.keys), ...(all[g] ?? []).map(([keys, title]) => ({ keys, title }))]] as const)

const mark = (text: string, q: string) => {
  const at = q ? text.toLowerCase().indexOf(q) : -1
  return at < 0 ? text : [text.slice(0, at), <mark key="m">{text.slice(at, at + q.length)}</mark>, text.slice(at + q.length)]
}

const assign = (a: Action, keys: string | null) => {
  const old = keysOf(a)
  const other = ACTION_LIST.find((b) => b !== a && b.group && keysOf(b) === (keys ?? a.keys))
  const next = new Map(Object.entries(settings.keys))
  const put = (x: Action, k: string) => (k === x.keys ? next.delete(x.id) : next.set(x.id, k))
  put(a, keys ?? a.keys)
  if (other) put(other, old)
  setSettings({ keys: Object.fromEntries(next) })
  return other ? `${other.title} takes ${old}` : null
}

export function Shortcuts() {
  const [query, setQuery] = useState('')
  const [recording, setRecording] = useState<string | null>(null)
  const [note, setNote] = useState<string | null>(null)
  const remapped = useSettings().keys
  const q = query.trim().toLowerCase()
  const keys = (r: Action | { keys: string }) => ('group' in r ? keysOf(r) : r.keys)
  const groups = groupsOf()
    .map(([g, rows]) => [g, rows.filter((r) => `${g} ${r.title} ${keys(r)}`.toLowerCase().includes(q))] as const)
    .filter(([, rows]) => rows.length)
  return (
    <>
      <div className="settings-tools">
        <input className="help-search" aria-label="Search shortcuts" placeholder="Search" autoFocus value={query} onChange={(e) => setQuery(e.target.value)} />
        {Object.keys(remapped).length > 0 && (
          <Button variant="secondary" onClick={() => setSettings({ keys: {} })}>
            Reset shortcuts
          </Button>
        )}
      </div>
      {note && (
        <p className="settings-note" role="status">
          {note}
        </p>
      )}
      <div className="help-grid">
        {groups.map(([group, rows]) => (
          <section key={group} aria-label={group}>
            <h3>{group}</h3>
            <div className="settings-card">
              {rows.map((r) => (
                <div key={r.title} className="help-r" data-remapped={('id' in r && r.id in remapped) || undefined}>
                  <span>{mark(r.title, q)}</span>
                  {'id' in r && r.id in remapped && <Button variant="icon" label={`Reset ${r.title}`} tip="Reset to the default" onClick={() => setNote(assign(r, null))} icon="reset" />}
                  {'group' in r && !r.native ? (
                    <Button
                      className="help-keys"
                      label={`Shortcut for ${r.title}`}
                      tip="Click and press new keys, Backspace for the default"
                      data-recording={recording === r.title || undefined}
                      onClick={() => setRecording(r.title)}
                      onBlur={() => setRecording(null)}
                      onKeyDown={(e) => {
                        if (recording !== r.title) return
                        e.preventDefault()
                        e.stopPropagation()
                        const combo = comboOf(e.nativeEvent)
                        if (!combo) return
                        const keeper = keeperOf(combo)
                        if (keeper) return setNote(`Those keys stay with ${keeper}. Press others.`)
                        if (combo !== 'Escape') setNote(assign(r, e.key === 'Backspace' ? null : combo))
                        setRecording(null)
                      }}
                    >
                      {recording === r.title ? (
                        <span className="keys-hint">
                          Press a key · <Keys keys="Esc" /> cancels
                        </span>
                      ) : (
                        <Keys keys={keys(r)} />
                      )}
                    </Button>
                  ) : (
                    <Keys keys={r.keys} />
                  )}
                </div>
              ))}
            </div>
          </section>
        ))}
      </div>
      {!groups.length && <p className="settings-note">No shortcut matches.</p>}
    </>
  )
}
