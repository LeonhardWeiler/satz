import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Button } from './controls'
import { Engine } from './engine/engine'
import { type Editor } from './editor'
import { ask, begin, cover, evictable, findGranted, open, openProject, projects, removeProject, show, type Project } from './file'
import { Icon } from './icons'
import { Modal } from './Popover'
import type { Snapshot } from './types'
import booklet from '../../examples/booklet.satz?url'
import poster from '../../examples/poster.satz?url'
import './Home.css'

const EXAMPLES = [
  ['Satz booklet', 'A5, 8 pages, master pages', booklet, 'booklet.satz'],
  ['Poster', 'A2, CMYK with a spot color', poster, 'poster.satz'],
  ['Sample', 'A5, 1 page with shapes and text', null, 'Untitled.satz'],
] as const

export const ago = (at: number) => {
  const m = Math.floor((Date.now() - at) / 60000)
  if (m < 1) return 'Edited just now'
  if (m < 60) return `Edited ${m} min ago`
  if (m < 1440) return `Edited ${Math.floor(m / 60)} h ago`
  return `Edited ${new Date(at).toLocaleDateString()}`
}

const load = (set: (list: Project[]) => void) => projects().then(set, () => set([]))

const Thumb = ({ bytes }: { bytes?: Uint8Array | undefined }) => <span className="home-thumb">{bytes ? <img src={`data:image/png;base64,${bytes.toBase64()}`} alt="" /> : <Icon name="doc" />}</span>

export function Home({ editor, onNew, children }: { editor: Editor; onNew: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null)
  const [list, setList] = useState<Project[]>([])
  const [atRisk, setAtRisk] = useState(false)
  const [thumbs, setThumbs] = useState<(Uint8Array | undefined)[]>([])
  useEffect(() => {
    ref.current!.focus()
    void load(setList)
    void evictable().then(setAtRisk, console.error)
    void Promise.all(
      EXAMPLES.map(async ([, , url]) => {
        const e = url ? new Engine() : Engine.sample()
        try {
          if (url) e.load(new Uint8Array(await (await fetch(url)).arrayBuffer()), [])
          return cover(e, JSON.parse(e.snapshot()) as Snapshot)
        } catch {
          return undefined
        } finally {
          e.free()
        }
      }),
    ).then(setThumbs)
  }, [])

  const example = async (url: string | null, name: string) => {
    try {
      if (url) {
        const r = await fetch(url)
        if (!r.ok) throw new Error(`${r.status} ${r.statusText}`)
        await begin(editor, new Uint8Array(await r.arrayBuffer()), { name, handle: null })
        void findGranted(editor)
      } else {
        const e = Engine.sample()
        try {
          await begin(editor, e.save())
        } finally {
          e.free()
        }
      }
    } catch (e) {
      editor.fail(`Could not open ${name}: ${(e as Error).message}. Create a new document instead.`)
    }
  }
  const back = () => editor.project && show(editor, editor.project)
  const remove = async (p: Project) => {
    if (!(await ask(`Delete ${p.name} from this browser?`, 'Delete'))) return
    await removeProject(editor, p.id).catch((e: unknown) => editor.fail(`Could not delete ${p.name}: ${(e as Error).message}.`))
    void load(setList)
  }

  return (
    <Modal ref={ref} className="home" aria-label="Projects" tabIndex={-1} onClose={back}>
      <header className="home-bar">
        <div className="brand">
          <span className="mark" aria-hidden="true" />
          <h1>Satz</h1>
        </div>
        {editor.project && <Button variant="icon" label="Close" tip="Close (Esc)" onClick={back} icon="close" />}
      </header>
      <section className="home-main">
        <h2>Projects</h2>
        <h3>Recent</h3>
        {atRisk && list.length > 0 && <p>The browser may delete these projects when it runs low on space. Save the ones you need as files.</p>}
        <ul className="home-grid" aria-label="Recent">
          {list.map((p) => (
            <li key={p.id} className="home-card">
              <Button onClick={() => void openProject(editor, p.id)}>
                <Thumb bytes={p.thumb} />
                <strong>{p.name.replace(/\.satz$/, '')}</strong>
                <small>{ago(p.at)}</small>
              </Button>
              <Button variant="icon" danger label={`Delete ${p.name}`} tip="Delete" onClick={() => void remove(p)} icon="trash" />
            </li>
          ))}
          <li className="home-new">
            <Button variant="primary" onClick={onNew}>
              <Icon name="plus" />
              New document
            </Button>
            <Button variant="secondary" onClick={() => void open(editor)}>
              <Icon name="folder" />
              Open or import…
            </Button>
          </li>
        </ul>
        <h3>Examples</h3>
        <ul className="home-grid" aria-label="Examples">
          {EXAMPLES.map(([title, text, url, name], i) => (
            <li key={title} className="home-card">
              <Button onClick={() => void example(url, name)}>
                <Thumb bytes={thumbs[i]} />
                <strong>{title}</strong>
                <small>{text}</small>
              </Button>
            </li>
          ))}
        </ul>
      </section>
      {children}
    </Modal>
  )
}
