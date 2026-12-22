import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import init, { Engine } from './engine/engine'
import { App } from './App'
import { Button, restorePanels } from './controls'
import { Editor, onTrap } from './editor'
import { openProject, show, storedFonts, takeOver, upgrade, warm } from './file'
import { followBrowser } from './settings'

followBrowser()
restorePanels()
const root = createRoot(document.getElementById('root')!)
addEventListener('pointerdown', () => document.documentElement.toggleAttribute('data-pointer', true), true)

const notice = (title: string, text: string, reload = false) =>
  root.render(
    <main className="notice" role="alert">
      <h1>{title}</h1>
      <p>{text}</p>
      {reload && <Button onClick={() => location.reload()}>Reload</Button>}
    </main>,
  )

if (!document.createElement('canvas').getContext('webgl2')) {
  notice('WebGL 2 is not available', 'Satz needs WebGL 2 for the print colour preview and image adjustments. Turn on hardware acceleration in your browser settings, or open Satz in a current Chrome or Firefox.')
} else {
  upgrade.waits = () => notice('Satz was updated', 'Another tab still uses the version before. Close the other Satz tabs to go on; save documents marked "Not autosaving" first.')
  try {
    const [, fonts, alone] = await Promise.all([
      init(),
      storedFonts().catch(() => []),
      new Promise<boolean>((got) => {
        if (!('locks' in navigator)) return got(true)
        void navigator.locks.request('satz', { ifAvailable: true }, (lock) => {
          got(!!lock)
          return lock && new Promise(() => {})
        })
      }),
    ])
    const engine = new Engine()
    for (const bytes of fonts) engine.addFont(bytes)
    const editor = new Editor(engine)
    const stop = () => {
      notice('Satz stopped', 'The engine failed. Reload the page to go on from the last autosave.', true)
      editor.set({ autosaves: false })
    }
    onTrap(() => queueMicrotask(stop))
    upgrade.wanted = () => {
      editor.set({ autosaves: false })
      editor.fail('Satz was updated in another tab. This tab no longer autosaves; save the file with Ctrl+S or reload the page.')
    }
    let midnight: ReturnType<typeof setTimeout> | undefined
    const day = () => {
      const now = new Date()
      editor.setToday(now)
      clearTimeout(midnight)
      midnight = setTimeout(day, new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1).getTime() - now.getTime())
    }
    day()
    document.addEventListener('visibilitychange', day)
    if (!alone) {
      editor.set({ autosaves: false })
      editor.fail('Satz is open in another tab. This tab does not autosave; save the file with Ctrl+S.')
    }
    const id = location.hash.slice(1)
    if (id) await openProject(editor, id)
    if (!alone)
      void navigator.locks.request('satz', async () => {
        await takeOver(editor)
        return new Promise(() => {})
      })
    if (!editor.project) show(editor, null)
    root.render(
      <StrictMode>
        <App editor={editor} />
      </StrictMode>,
    )
    warm()
    if (import.meta.env.PROD && 'serviceWorker' in navigator) navigator.serviceWorker.register(`${import.meta.env.BASE_URL}sw.js`).catch(console.error)
  } catch (e) {
    console.error(e)
    notice('Satz could not start', 'Loading the engine failed. Check your connection and reload the page.', true)
  }
}
