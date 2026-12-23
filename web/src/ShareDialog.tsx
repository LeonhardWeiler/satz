import { useState } from 'react'
import { Button } from './controls'
import { useEditor, type Editor } from './editor'
import { LIVE, share, unshare } from './live'
import { Modal } from './Popover'
import './ShareDialog.css'

export function ShareDialog({ editor, onClose }: { editor: Editor; onClose: () => void }) {
  const live = useEditor(editor, (e) => e.live)
  const [copied, setCopied] = useState(false)
  const start = () => void share(editor).catch((e: unknown) => editor.fail(`Could not share: ${(e as Error).message}.`))
  const copy = (link: string) =>
    navigator.clipboard.writeText(link).then(
      () => setCopied(true),
      (e: unknown) => editor.fail(`Could not copy: ${(e as Error).message}.`),
    )
  return (
    <Modal className="ask share-dialog" aria-label="Share" onClose={onClose}>
      <header>
        <h2>Share</h2>
        <Button variant="icon" label="Close" tip="Close (Esc)" onClick={onClose} icon="close" />
      </header>
      {live ? (
        <>
          <p>Everyone with this link edits the project live.</p>
          <div className="share-link">
            <input className="field" aria-label="Link to edit" readOnly value={live.link} onFocus={(e) => e.target.select()} />
            <Button variant="primary" onClick={() => void copy(live.link)}>
              {copied ? 'Copied' : 'Copy'}
            </Button>
          </div>
          <footer>
            <span role="status" data-live={live.state}>
              {LIVE[live.state]}
            </span>
            <Button variant="secondary" danger disabled={live.state !== 'live'} onClick={() => void unshare(editor)}>
              Stop sharing
            </Button>
          </footer>
        </>
      ) : (
        <>
          <p>Sharing gives you a link. Everyone who has it edits this project live. The server keeps the project encrypted and cannot read it; only the link opens it. A project nobody opens for 90 days is deleted there.</p>
          <div>
            <Button variant="primary" onClick={start}>
              Create link
            </Button>
          </div>
        </>
      )}
    </Modal>
  )
}
