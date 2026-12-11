import { useRef, useState } from 'react'
import type { Editor } from './editor'
import { Button, Listbox } from './controls'
import { Icon } from './icons'
import { pageName, type Version } from './model'
import { Modal } from './Popover'

const day = (t: number) => new Date(t * 1000).toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })
const time = (t: number) => new Date(t * 1000).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit', second: '2-digit' })

export function History({ editor, onClose }: { editor: Editor; onClose: () => void }) {
  const [versions] = useState(() => editor.engine.versions())
  const [snapshot] = useState(editor.snapshot)
  const [was] = useState(() => ({ page: editor.pageId, selection: editor.selection }))
  const [shown, setShown] = useState(versions[0])
  const frame = useRef(0)
  const show = (v: Version) => {
    if (v === shown) return
    setShown(v)
    cancelAnimationFrame(frame.current)
    frame.current = requestAnimationFrame(() => editor.preview(v === versions[0] ? null : v))
  }
  const close = () => {
    cancelAnimationFrame(frame.current)
    editor.preview(null)
    onClose()
  }
  const cancel = () => {
    close()
    editor.showPage(was.page, editor.back)
    editor.set({ selection: was.selection })
  }
  const restore = (v: Version) => {
    if (v === versions[0]) return cancel()
    close()
    editor.apply({ type: 'restore', peer: v.peer, counter: v.counter })
    editor.say(`Restored the version of ${time(v.time)}.`, { label: 'Undo', run: () => editor.apply({ type: 'undo' }) })
  }

  return (
    <Modal className="palette history" aria-label="Version history" onClose={cancel}>
      <div className="pal-top">
        <Icon name="clock" />
        <span className="pal-in">Version history</span>
        <Button variant="icon" label="Close" tip="Close (Esc)" onClick={cancel} icon="close" />
      </div>
      <Listbox className="pal-list" label="Versions" items={versions} selected={(v) => v === shown}>
        {(option) =>
          versions.map((v, i) => (
            <div key={`${v.peer}${v.counter}`} role="presentation">
              {(i === 0 || day(v.time) !== day(versions[i - 1]?.time ?? v.time)) && <div className="pal-g">{day(v.time)}</div>}
              <Button className="pal-it" {...option(v)} onMouseEnter={() => show(v)} onFocus={() => show(v)} onClick={() => restore(v)}>
                <span className="pal-t">{time(v.time)}</span>
                <small>{[i === 0 && 'Current', pageName(snapshot, v.page), v.restored ? 'Restored' : `${v.edits} ${v.edits === 1 ? 'edit' : 'edits'}`].filter(Boolean).join(' · ')}</small>
              </Button>
            </div>
          ))
        }
      </Listbox>
    </Modal>
  )
}
