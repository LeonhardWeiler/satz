import { useRef } from 'react'
import { Button, Check, Select } from './controls'
import { useEditor, type Editor } from './editor'
import { matches, NO_QUERY, type Match, type Query } from './find'
import './Find.css'

export function Find({ editor }: { editor: Editor }) {
  const input = useRef<HTMLInputElement>(null)
  const query = useEditor(editor, (e) => e.query)
  const { find, replace, matchCase, words, style } = query
  const ask = (patch: Partial<Query>) => editor.set({ query: { ...editor.query, ...patch } })
  const onClose = () => editor.set({ finding: false, query: NO_QUERY })
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const editing = useEditor(editor, (e) => e.editing)
  const all = useEditor(editor, (e) => e.found)
  const story = editing && editor.nodes.get(editing.id)?.node
  const head = story?.kind === 'text' ? story.story : null
  const lo = editing ? Math.min(editing.anchor, editing.focus) : 0
  const hi = editing ? Math.max(editing.anchor, editing.focus) : 0
  const current = all.findIndex((m) => m.story === head && m.at === lo && m.end === hi)
  const show = (m: Match) => editor.set({ editing: { id: m.story, anchor: m.at, focus: m.end } })
  const next = (d: 1 | -1) => {
    if (!all.length) return
    const after = all.findIndex((m) => (m.story === head ? m.at >= hi : false))
    const i = current >= 0 ? current + d : d > 0 ? Math.max(0, after) : (after > 0 ? after : all.length) - 1
    const m = all[(i + all.length) % all.length]
    if (m) show(m)
  }
  const replaceOne = () => {
    const m = all[current]
    if (!m) return next(1)
    editor.apply({ type: 'editText', id: m.story, range: [m.at, m.end], text: replace })
    const rest = matches(editor.snapshot, query)
    const following = rest.slice(current).find((r) => r.story !== m.story || r.at >= m.at + replace.length) ?? rest[0]
    if (following) show(following)
  }
  const replaceAll = () => {
    editor.batch(() => {
      for (const m of all.toReversed()) editor.apply({ type: 'editText', id: m.story, range: [m.at, m.end], text: replace })
    })
    input.current!.focus()
    editor.say(`Replaced ${all.length} ${all.length === 1 ? 'match' : 'matches'}.`)
  }
  return (
    <section
      className="find"
      role="dialog"
      aria-label="Find and replace"
      onKeyDown={(e) => {
        if (e.key !== 'Escape') return
        e.preventDefault()
        e.stopPropagation()
        onClose()
      }}
    >
      <div className="find-row">
        <label className="field">
          <input
            ref={input}
            aria-label="Find"
            placeholder="Find"
            autoFocus
            autoComplete="off"
            aria-invalid={!!find && !all.length}
            value={find}
            onChange={(e) => ask({ find: e.currentTarget.value })}
            onKeyDown={(e) => e.key === 'Enter' && next(e.shiftKey ? -1 : 1)}
          />
        </label>
        <span className="find-acts">
          <span className="find-count" aria-live="polite">
            {find && (current >= 0 ? `${current + 1} of ${all.length}` : `${all.length} found`)}
          </span>
          <Button variant="icon" label="Previous match" tip="Previous match (Shift Enter)" disabled={!all.length} onClick={() => next(-1)} icon="arrowUp" />
          <Button variant="icon" label="Next match" tip="Next match (Enter)" disabled={!all.length} onClick={() => next(1)} icon="arrowDown" />
          <Button variant="icon" label="Close" tip="Close (Esc)" onClick={onClose} icon="close" />
        </span>
      </div>
      <div className="find-row">
        <label className="field">
          <input aria-label="Replace with" placeholder="Replace with" autoComplete="off" value={replace} onChange={(e) => ask({ replace: e.currentTarget.value })} onKeyDown={(e) => e.key === 'Enter' && replaceOne()} />
        </label>
        <span className="find-acts">
          <Button variant="secondary" disabled={!all.length} onClick={replaceOne}>
            Replace
          </Button>
          <Button variant="secondary" disabled={!all.length} onClick={replaceAll}>
            Replace all
          </Button>
        </span>
      </div>
      <div className="find-row find-options">
        <Check label="Match case" value={matchCase} set={(matchCase) => ask({ matchCase })} />
        <Check label="Whole words" value={words} set={(words) => ask({ words })} />
        <Select label="In text style" prefix="Style" value={style} options={Object.fromEntries([['', 'Any'] as const, ...snapshot.textStyles.map((s) => [s.id, s.name] as const)])} onChange={(style) => ask({ style })} />
      </div>
    </section>
  )
}
