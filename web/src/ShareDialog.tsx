import { useState } from 'react'
import { Button, NameInput } from './controls'
import { useEditor, type Editor } from './editor'
import { LIVE, share, unshare } from './live'
import { Modal } from './Popover'
import { setSettings, useSettings } from './settings'
import './ShareDialog.css'

export function ShareDialog({ editor, onClose }: { editor: Editor; onClose: () => void }) {
  const live = useEditor(editor, (e) => e.live)
  const { name } = useSettings()
  const [copied, setCopied] = useState('')
  const start = () => void share(editor).catch((e: unknown) => editor.fail(`Could not share: ${(e as Error).message}.`))
  const copy = (link: string) =>
    navigator.clipboard.writeText(link).then(
      () => setCopied(link),
      (e: unknown) => editor.fail(`Could not copy: ${(e as Error).message}.`),
    )
  const row = (label: string, link: string) => (
    <div className="share-row">
      <span>{label}</span>
      <div className="share-link">
        <input className="field" aria-label={label} readOnly value={link} onFocus={(e) => e.target.select()} />
        <Button variant="secondary" label={`Copy the link: ${label.toLowerCase()}`} onClick={() => void copy(link)}>
          {copied === link ? 'Copied' : 'Copy'}
        </Button>
      </div>
    </div>
  )
  return (
    <Modal className="ask share-dialog" aria-label="Share" onClose={onClose}>
      <header>
        <h2>Share</h2>
        <Button variant="icon" label="Close" tip="Close (Esc)" onClick={onClose} icon="close" />
      </header>
      {live ? (
        <>
          <div className="share-row">
            <span>Your name</span>
            <div className="field">
              <NameInput label="Your name" value={name} blank onCommit={(name) => setSettings({ name: name.slice(0, 40) })} />
            </div>
          </div>
          {live.edit ? row('Can edit', live.edit) : <p>You see the project live and can make a copy to edit it.</p>}
          {row('Can view', live.view)}
          {live.edit && <p>Your fonts come with the project and work only in it. Check that their licences allow this.</p>}
          <footer>
            <span role="status" data-live={live.state}>
              {LIVE[live.state]}
            </span>
            {live.edit && (
              <Button variant="secondary" danger disabled={live.state !== 'live'} onClick={() => void unshare(editor)}>
                Stop sharing
              </Button>
            )}
          </footer>
        </>
      ) : (
        <>
          <p>Sharing gives you two links, one to edit this project live and one to only view it. The server keeps the project encrypted and cannot read it; only a link opens it. A project nobody opens for 90 days is deleted there.</p>
          <div>
            <Button variant="primary" onClick={start}>
              Create links
            </Button>
          </div>
        </>
      )}
    </Modal>
  )
}
