import { Fragment } from 'react'
import { Button } from './controls'
import { addPage } from './commands'
import { useEditor, type Editor } from './editor'
import { Icon } from './icons'
import { pageName } from './model'
import { useSettings } from './settings'
import './Switcher.css'

export function Switcher({ editor }: { editor: Editor }) {
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const current = useEditor(editor, (e) => e.pageId)
  const viewing = useEditor(editor, (e) => e.viewing)
  const spread = useSettings().layers === 'spread'
  const master = snapshot.masters.find((m) => m.id === current)
  if (master) {
    return (
      <div className="switcher">
        <span className="switcher-total">{master.name}</span>
      </div>
    )
  }
  const { spreads, pages } = snapshot
  const k = spreads.findIndex((s) => s.includes(current))
  const show = (id?: string) => id && editor.showPage(id)
  const go = (i: number) => show(spreads[i]?.[0])
  return (
    <nav className="switcher" aria-label="Spreads">
      <Button variant="icon" action="previousSpread" disabled={k <= 0} onClick={() => go(k - 1)} icon="left" />
      <span className="switcher-at">
        {spreads[k]?.map((id, i) => {
          const name = pageName(snapshot, id)
          return (
            <Fragment key={id}>
              {i > 0 && '–'}
              <Button aria-pressed={spread || id === current} label={name} tip={`${name}, its layers`} onClick={() => editor.showPage(id)}>
                {snapshot.labels[pages.findIndex((p) => p.id === id)]}
              </Button>
            </Fragment>
          )
        })}
        <span className="switcher-total">/ {pages.length}</span>
      </span>
      <Button variant="icon" action="nextSpread" disabled={k >= spreads.length - 1} onClick={() => go(k + 1)} icon="chevron" />
      {!viewing && <Button variant="icon" action="addPage" onClick={() => addPage(editor)} icon="plus" />}
    </nav>
  )
}

export function MasterBanner({ editor }: { editor: Editor }) {
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const current = useEditor(editor, (e) => e.pageId)
  const master = snapshot.masters.find((m) => m.id === current)
  if (!master) return null
  const used = snapshot.pages.filter((p) => p.master === master.id).length
  return (
    <div className="banner">
      <Icon name="master" />
      <span>
        Editing master <strong>{master.name}</strong>, used by {used} {used === 1 ? 'page' : 'pages'}
      </span>
      <Button tip="Done (Esc)" onClick={() => editor.exitMaster()}>
        Done
      </Button>
    </div>
  )
}
