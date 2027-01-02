import { lazy, Suspense, useEffect, useState, type ComponentType } from 'react'
import { NARROW, useMedia } from './media'
import { Canvas, useZoom } from './Canvas'
import { Button, Edge, NameInput, Tabs } from './controls'
import { able, ACTIONS, MENU, offered, type ActionId } from './commands'
import { actionItem, ContextMenu } from './ContextMenu'
import { CLIP, useEditor, type Editor } from './editor'
import { Find } from './Find'
import { autosave, autosaving, drop, flush, placeImages, show, type Handle } from './file'
import { Icon } from './icons'
import { LIVE } from './live'
import { Others } from './Others'
import { ignored, isTyping, keysOf, onKey, watchKey } from './keys'
import { Layers } from './Layers'
import { isError, Preflight } from './Preflight'
import { pasted } from './App.logic'
import { exportAs, quickExport, showDialog, side, togglePanel } from './session'
import { Modal } from './Popover'
import { Properties } from './Properties'
import { Start } from './Start'
import { Home } from './Home'
import { Assets } from './Assets'
import { Switcher } from './Switcher'
import { Toolbar } from './Toolbar'
import { Tooltip } from './Tooltip'
import './App.css'

function Unloaded({ onClose }: { onClose: () => void }) {
  return (
    <Modal className="ask" role="alertdialog" aria-label="Could not load" onClose={onClose}>
      <p>Could not load this part of Satz. Check your connection and reload the page.</p>
      <div>
        <Button variant="secondary" onClick={onClose}>
          Cancel
        </Button>
        <Button variant="primary" onClick={() => location.reload()}>
          Reload
        </Button>
      </div>
    </Modal>
  )
}

const part = <P extends { onClose: () => void }>(load: () => Promise<ComponentType<P>>) =>
  lazy(() =>
    load().then(
      (c) => ({ default: c }),
      () => ({ default: Unloaded as ComponentType<P> }),
    ),
  )
const Settings = part(() => import('./SettingsDialog').then((m) => m.Settings))
const History = part(() => import('./History').then((m) => m.History))
const Share = part(() => import('./ShareDialog').then((m) => m.ShareDialog))
const Overview = part(() => import('./Overview').then((m) => m.Overview))
const Palette = part(() => import('./Palette').then((m) => m.Palette))

const SHOWS: Partial<Record<ActionId, [label: string, panel: 'rulers' | 'left' | 'right']>> = {
  showOrHideRulers: ['Rulers', 'rulers'],
  showOrHideLeftPanel: ['Left panel', 'left'],
  showOrHideRightPanel: ['Right panel', 'right'],
}

export function App({ editor }: { editor: Editor }) {
  const status = useEditor(editor, (e) => e.status)
  const statusError = useEditor(editor, (e) => e.statusError)
  const statusAction = useEditor(editor, (e) => e.statusAction)
  const say = editor.say
  const dirty = useEditor(editor, (e) => e.dirty)
  const name = useEditor(editor, (e) => e.file.name)
  const title = name.replace(/\.satz$/, '')
  const unkept = useEditor(editor, (e) => !autosaving(e)) && (
    <span className="unkept" title="Edits in this tab are not autosaved. Save the file with Ctrl+S.">
      <Icon name="error" />
      Not autosaving
    </span>
  )
  const overview = useEditor(editor, (e) => e.overview !== null)
  const preflight = useEditor(editor, (e) => e.preflight)
  const issues = useEditor(editor, (e) => e.snapshot.preflight)
  const errors = issues.filter(isError).length
  const home = useEditor(editor, (e) => e.home)
  const live = useEditor(editor, (e) => e.live?.state)
  const viewing = useEditor(editor, (e) => e.viewing)

  const exporting = useEditor(editor, (e) => e.exporting)
  const starting = useEditor(editor, (e) => e.starting)
  const dialog = useEditor(editor, (e) => e.dialog)
  const finding = useEditor(editor, (e) => e.finding)
  const menu = useEditor(editor, (e) => e.menu)
  const setMenu = (menu: Editor['menu']) => editor.set({ menu })
  const zoom = useZoom()
  const [renaming, setRenaming] = useState(false)
  const tab = useEditor(editor, (e) => e.tab)
  const selected = useEditor(editor, (e) => e.selection.length > 0)
  const picked = useEditor(editor, (e) => e.selection.join())
  const hidden = useEditor(editor, (e) => e.hidden)
  const narrow = useMedia(NARROW)
  const at = (panel: Parameters<typeof side>[0]) => side(panel, narrow)

  useEffect(() => autosave(editor), [editor])
  useEffect(() => {
    document.title = `${dirty ? '* ' : ''}${name} - Satz`
  }, [dirty, name])

  useEffect(() => {
    const f = (e: KeyboardEvent) => onKey(editor, e)
    window.addEventListener('keydown', watchKey, true)
    window.addEventListener('keydown', f)
    return () => {
      window.removeEventListener('keydown', watchKey, true)
      window.removeEventListener('keydown', f)
    }
  }, [editor])

  useEffect(() => {
    const onMenu = (e: MouseEvent) => {
      if (ignored(e) || isTyping(e) || !(e.target as Element).closest('.stage, .layers')) return
      e.preventDefault()
      editor.set({ menu: { x: e.clientX, y: e.clientY } })
    }
    window.addEventListener('contextmenu', onMenu)
    return () => window.removeEventListener('contextmenu', onMenu)
  }, [editor])

  useEffect(() => {
    const clip = (e: ClipboardEvent) => {
      if (ignored(e) || isTyping(e) || !e.clipboardData) return
      const ids = editor.selection
      if (e.type === 'paste') {
        const p = pasted(e.clipboardData.getData(CLIP), [...e.clipboardData.files], e.clipboardData.getData('text/plain'), editor.copied)
        if (p.kind === 'clip') editor.paste(p.clip)
        else if (p.kind === 'images') void drop(editor, p.images)
        else if (p.kind === 'text') editor.pasteText(p.text)
        else editor.paste()
      } else {
        if (!ids.length || (e.type === 'cut' && !able(editor, ACTIONS.cut))) return
        e.clipboardData.setData('text/plain', editor.copy(ids))
        e.clipboardData.setData(CLIP, editor.clip!)
        if (e.type === 'cut') editor.apply({ type: 'delete', ids })
      }
      e.preventDefault()
    }
    const types = ['copy', 'cut', 'paste'] as const
    types.forEach((t) => window.addEventListener(t, clip))
    return () => types.forEach((t) => window.removeEventListener(t, clip))
  }, [editor])

  useEffect(() => {
    const files = (e: DragEvent) => e.dataTransfer?.types.includes('Files')
    const over = (e: DragEvent) => files(e) && e.preventDefault()
    const onDrop = (e: DragEvent) => {
      if (!files(e)) return
      e.preventDefault()
      const items = [...e.dataTransfer!.items].filter((i) => i.kind === 'file') as (DataTransferItem & { getAsFileSystemHandle?(): Promise<Handle | null> })[]
      void drop(
        editor,
        [...e.dataTransfer!.files],
        items.map((i) => i.getAsFileSystemHandle?.() ?? Promise.resolve(null)),
      )
    }
    window.addEventListener('dragover', over)
    window.addEventListener('drop', onDrop)
    return () => {
      window.removeEventListener('dragover', over)
      window.removeEventListener('drop', onDrop)
    }
  }, [editor])

  const off = (panel: 'left' | 'right') => hidden.ui || hidden[at(panel)]
  const bar = (
    <p className={statusError ? 'status error' : 'status'} role="status">
      {statusError && <Icon name="error" />}
      {status}
      {statusAction && (
        <Button
          variant="secondary"
          onClick={() => {
            say('')
            statusAction.run()
          }}
        >
          {statusAction.label}
        </Button>
      )}
    </p>
  )

  return (
    <main className={['app', narrow && 'narrow', hidden[at('left')] && 'no-left', hidden[at('right')] && 'no-right', hidden.ui && 'no-ui', hidden.rulers && 'no-rulers'].filter(Boolean).join(' ')}>
      <div className="left" inert={off('left')}>
        <Edge side="left" />
        <div className="brand" title="Double-click to rename" onDoubleClick={() => setRenaming(!viewing)} onBlur={() => setRenaming(false)}>
          <Button className="mark" label="Projects" onClick={() => void flush().then(() => show(editor, null))} />
          {renaming ? (
            <>
              <NameInput label="Document name" value={title} autoFocus onCommit={(v) => editor.saved({ ...editor.file, name: `${v}.satz` }, '')} />
              <span className="ext">.satz</span>
            </>
          ) : (
            <h1>
              {title}
              <span className="ext">.satz</span>
            </h1>
          )}
          {unkept}
        </div>
        <Tabs label="Left panel" tabs={['Layers', 'Assets'] as const} value={tab} onChange={(tab) => editor.set({ tab })} />
        {tab === 'Layers' ? (
          <Layers editor={editor} />
        ) : (
          <fieldset disabled={viewing}>
            <Assets editor={editor} />
          </fieldset>
        )}
      </div>
      <header className="bar" inert={hidden.ui}>
        <div className="bar-side">
          {off('left') && (
            <>
              <span className="bar-name">
                {title}
                <span className="ext">.satz</span>
              </span>
              {unkept}
              <span className="sep" />
            </>
          )}
          {viewing ? (
            <>
              <span className="viewing">View only</span>
              <Button variant="secondary" onClick={() => ACTIONS.makeCopy.run(editor)}>
                Make a copy
              </Button>
            </>
          ) : (
            !overview && <Toolbar editor={editor} onPlaceImage={() => void placeImages(editor)} />
          )}
        </div>
        <div className="bar-mid">{!overview && <Switcher editor={editor} />}</div>
        <div className="bar-side end">
          <Button
            variant="tool"
            className="zoom"
            label={`Zoom ${zoom}%`}
            aria-haspopup="menu"
            aria-expanded={menu?.sub === 'zoom'}
            onClick={(e) => {
              const r = e.currentTarget.getBoundingClientRect()
              setMenu({ x: r.left, y: r.bottom, sub: 'zoom' })
            }}
          >
            {zoom}%
          </Button>
          <Button variant="tool" className="palette-button" tip="Search commands, layers and pages" action="commandPalette" onClick={() => showDialog(editor, 'palette')} icon="search" />
          <Button variant="tool" className="toggle" action="pageOverview" aria-pressed={overview} onClick={() => editor.toggleOverview()} icon="pages" />
          <span className="sep" />
          {!viewing && <Button variant="tool" action="versionHistory" onClick={() => showDialog(editor, 'history')} icon="clock" />}
          <Button variant="tool" action="settings" onClick={() => showDialog(editor, 'settings')} icon="settings" />
          <Button
            variant="tool"
            className="pf-count"
            data-sev={errors ? 'error' : issues.length ? 'warn' : undefined}
            label={issues.length ? `Preflight, ${errors ? `${errors} error${errors === 1 ? '' : 's'}, ` : ''}${issues.length} issue${issues.length === 1 ? '' : 's'}` : 'Preflight and export options'}
            tip="Preflight and export options"
            action="preflight"
            aria-pressed={preflight}
            onClick={() => editor.togglePreflight()}
          >
            <Icon name={issues.length ? 'warn' : 'ok'} />
            {issues.length > 0 && (errors || issues.length)}
          </Button>
          <Others editor={editor} />
          <Button variant="tool" className="share" label={live ? `Share, ${LIVE[live]}` : 'Share'} tip={live ? LIVE[live] : 'Share'} data-live={live} action="share" onClick={() => showDialog(editor, 'share')} icon="people" />
          <Button variant="primary" tip={errors ? 'Export: shows the errors first' : 'Export every page'} action="export" onClick={() => quickExport(editor)}>
            Export
          </Button>
        </div>
      </header>
      <Canvas editor={editor} />
      <Suspense>{overview && <Overview editor={editor} onClose={() => editor.set({ overview: null })} />}</Suspense>
      <div className="right" inert={off('right')}>
        <Edge side="right" />
        {preflight ? (
          <Preflight editor={editor} exporting={exporting} onExport={(format, pages) => exportAs(editor, format, pages)} />
        ) : (
          <fieldset disabled={viewing}>
            <Properties key={picked} editor={editor} />
          </fieldset>
        )}
      </div>
      {starting && <Start editor={editor} onClose={() => editor.set({ starting: false })} />}
      {finding && <Find editor={editor} />}
      <Suspense>
        {dialog === 'palette' && <Palette editor={editor} onClose={() => editor.set({ dialog: null })} />}
        {dialog === 'share' && <Share editor={editor} onClose={() => editor.set({ dialog: null })} />}
        {dialog === 'history' && <History editor={editor} onClose={() => editor.set({ dialog: null })} />}
        {(dialog === 'settings' || dialog === 'help') && <Settings page={dialog === 'help' ? 'shortcuts' : 'general'} onClose={() => editor.set({ dialog: null })} />}
      </Suspense>
      <Tooltip />
      {menu && (
        <ContextMenu
          anchor={() => new DOMRect(menu.x, menu.y)}
          label="Actions"
          onClose={() => setMenu(null)}
          items={MENU[menu.sub ?? (selected ? 'selected' : 'none')]
            .filter((t) => !t || t === 'Transform' || (t === 'Table' ? MENU.table : [t]).some((t) => t && t !== 'Transform' && t !== 'Table' && offered(editor, ACTIONS[t])))
            .map((title) => {
              if (title === 'Transform' || title === 'Table') return { label: title, run: () => setTimeout(() => setMenu({ ...menu, sub: title.toLowerCase() as 'transform' | 'table' })), keys: '›' }
              const a = title && ACTIONS[title]
              const shows = title && SHOWS[title]
              if (a && shows) return { label: shows[0], run: () => togglePanel(editor, shows[1]), checked: !hidden[at(shows[1])], keys: keysOf(a) }
              return a ? actionItem(editor, a) : null
            })}
        />
      )}
      {home ? (
        <Home editor={editor} onNew={() => editor.set({ starting: true })}>
          {bar}
        </Home>
      ) : (
        bar
      )}
    </main>
  )
}
