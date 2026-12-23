import { Button } from './controls'
import { useEditor, type Editor } from './editor'
import { pageName } from './model'
import { initial, who } from './presence'
import './Others.css'

const FIRST = 4

export function Others({ editor }: { editor: Editor }) {
  const others = useEditor(editor, (e) => e.others)
  const snapshot = useEditor(editor, (e) => e.snapshot)
  const all = [...others]
  const rest = all.slice(FIRST)
  if (!all.length) return null
  return (
    <div className="participants" role="group" aria-label="Others in this project">
      {all.slice(0, FIRST).map(([id, { name, page }]) => {
        const where = pageName(snapshot, page)
        const go = () => {
          editor.set({ overview: null })
          editor.showPage(page)
        }
        return (
          <Button key={id} className="participant" style={{ background: who(id) }} label={where ? `${name}, ${where}` : name} tip={where ? `${name}, ${where}` : name} disabled={!where} onClick={go}>
            {initial(name)}
          </Button>
        )
      })}
      {rest.length > 0 && <span title={rest.map(([, o]) => o.name).join(', ')}>+{rest.length}</span>}
    </div>
  )
}
