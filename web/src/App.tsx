import { lazy, Suspense, useEffect, useRef, useState } from 'react'
import type { CanvasKit } from 'canvaskit-wasm'
import { Canvas, useZoom } from './Canvas'
import { Button, Edge, FOCUSABLE, Keys, NameInput, Tabs } from './controls'
import { able, ACTIONS, MENU, ONLY_WHEN_ABLE, ui, type ActionId, type Panel } from './commands'
import { actionItem, ContextMenu } from './ContextMenu'
import { CLIP, useEditor, type Editor } from './editor'
import { Find } from './Find'
import { autosave, autosaving, download, drop, exportFile, flush, open, placeImages, save, show, type Handle } from './file'
import { Icon } from './icons'
import { ignored, isTyping, keysOf, onKey, watchKey } from './keys'
import { Layers } from './Layers'
import { type Format, isError, Preflight } from './Preflight'
import { Properties } from './Properties'
import { Start } from './Start'
import { Home } from './Home'
import { Assets } from './Assets'
import { Switcher } from './Switcher'
import { Toolbar } from './Toolbar'
import { Tooltip } from './Tooltip'

const Settings = lazy(() => import('./SettingsDialog').then((m) => ({ default: m.Settings })))
const History = lazy(() => import('./History').then((m) => ({ default: m.History })))
const Overview = lazy(() => import('./Overview').then((m) => ({ default: m.Overview })))
const Palette = lazy(() => import('./Palette').then((m) => ({ default: m.Palette })))

const NARROW = '(max-width: 999px)'

const REGIONS = ['.bar', '.left', '.overview, .canvas', '.right']
const ENTRIES = ['[role=tree] [tabindex="0"]', '[role=tab][aria-selected=true]', FOCUSABLE]
const reachable = (e: HTMLElement) => !e.closest('[inert]') && e.checkVisibility()

function cycleFocus(back: boolean) {
  const at = REGIONS.findIndex((s) => document.activeElement?.closest(s))
  const from = at < 0 ? (back ? 0 : REGIONS.length - 1) : at
  const order = back ? [...REGIONS.slice(from), ...REGIONS.slice(0, from)].reverse() : [...REGIONS.slice(from + 1), ...REGIONS.slice(0, from + 1)]
  for (const s of order) {
    const r = [...document.querySelectorAll<HTMLElement>(s)].find(reachable)
    if (!r) continue
    const f = r.matches('canvas') ? r : ENTRIES.flatMap((s) => [...r.querySelectorAll<HTMLElement>(s)]).find(reachable)
    if (f) return f.focus()
  }
}

const SHOWS: Partial<Record<ActionId, [label: string, panel: 'rulers' | 'left' | 'right']>> = {
  showOrHideRulers: ['Rulers', 'rulers'],
  showOrHideLeftPanel: ['Left panel', 'left'],
  showOrHideRightPanel: ['Right panel', 'right'],
}

export function App({ ck, editor }: { ck: CanvasKit; editor: Editor }) {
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

  const [exporting, setExporting] = useState(false)
  const lastFormat = useRef<Format>('pdf')
  const [starting, setStarting] = useState(false)
  const [dialog, setDialog] = useState<'palette' | 'help' | 'settings' | 'history' | null>(null)
  const showDialog = (d: 'palette' | 'help' | 'settings' | 'history') => {
    if (d === 'history') {
      editor.finishPen(false)
      editor.stopEditing()
    }
    setDialog(d)
  }
  const [finding, setFinding] = useState(false)
  const [menu, setMenu] = useState<{ x: number; y: number; sub?: 'transform' | 'table' | 'zoom' } | null>(null)
  const zoom = useZoom()
  const [renaming, setRenaming] = useState(false)
  const [tab, setTab] = useState<'Layers' | 'Assets'>('Layers')
  const selected = useEditor(editor, (e) => e.selection.length > 0)
  const picked = useEditor(editor, (e) => e.selection.join())
  const [hidden, setHidden] = useState({ left: false, right: false, leftNarrow: true, rightNarrow: true, ui: false, rulers: false })
  const [narrow, setNarrow] = useState(() => matchMedia(NARROW).matches)
  useEffect(() => {
    const m = matchMedia(NARROW)
    const f = () => setNarrow(m.matches)
    m.addEventListener('change', f)
    return () => m.removeEventListener('change', f)
  }, [])
  const side = (panel: Panel) => (narrow && (panel === 'left' || panel === 'right') ? (`${panel}Narrow` as const) : panel)
  const hide = (panel: Parameters<typeof side>[0]) => setHidden((h) => ({ ...h, [side(panel)]: !h[side(panel)] }))

  const exportAs = (format: Format, pages: number[]) => {
    if (exporting) return
    lastFormat.current = format
    const kind = format === 'zip' ? 'package' : format.toUpperCase()
    const image = format === 'png' || format === 'jpeg'
    const zipped = image && pages.length > 1
    const ext = zipped ? 'zip' : format === 'jpeg' ? 'jpg' : format
    const type = image && !zipped ? `image/${format}` : `application/${ext}`
    setExporting(true)
    say(`Exporting ${kind}…`)
    exportFile(editor, image ? { type: `image/${format}`, ppi: editor.snapshot.rasterPpi, title, pages } : { type: `application/${format}`, title, pages })
      .then(
        (bytes) => {
          const [page] = pages
          const file = image && !zipped && page !== undefined && editor.snapshot.pages.length > 1 ? `${title}-${page + 1}.${ext}` : `${title}.${ext}`
          download(bytes, file, type)
          say(`Exported ${zipped ? `${pages.length} pages as ${file}` : file}.`)
        },
        (e: unknown) => editor.fail(`Could not export the ${kind}: ${(e as Error).message}. Reload the page and try again.`),
      )
      .finally(() => setExporting(false))
  }
  const quickExport = () => {
    if (!editor.snapshot.preflight.some(isError))
      return exportAs(
        lastFormat.current,
        editor.snapshot.pages.map((_, i) => i),
      )
    if (!editor.preflight) editor.togglePreflight()
    setHidden((h) => ({ ...h, [side('right')]: false, ui: false }))
    requestAnimationFrame(() => document.querySelector<HTMLElement>('.pf-go')?.focus())
  }
  const saveFile = (as: boolean) => {
    say('Saving…')
    save(editor, as).then(
      () => say(`Saved ${editor.file.name}.`),
      (e: unknown) =>
        (e as Error).name === 'AbortError'
          ? say('')
          : editor.fail(
              <>
                Could not save {name}: {(e as Error).message}. Try Save as <Keys keys="Ctrl Shift S" />
              </>,
            ),
    )
  }

  useEffect(() => autosave(editor), [editor])
  useEffect(() => {
    document.title = `${dirty ? '* ' : ''}${name} - Satz`
  }, [dirty, name])

  useEffect(() => {
    Object.assign(ui, {
      start: () => setStarting(true),
      open: () => open(editor),
      save: saveFile,
      place: () => placeImages(editor),
      export: quickExport,
      find: () => setFinding(true),
      dialog: showDialog,
      focus: cycleFocus,
      hide: (panel: Panel) => {
        if (panel === 'ui')
          editor.say(
            hidden.ui ? (
              ''
            ) : (
              <>
                <Keys keys="Shift W" /> shows the interface again
              </>
            ),
          )
        hide(panel)
      },
    })
  })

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
      setMenu({ x: e.clientX, y: e.clientY })
    }
    window.addEventListener('contextmenu', onMenu)
    return () => window.removeEventListener('contextmenu', onMenu)
  }, [])

  useEffect(() => {
    const clip = (e: ClipboardEvent) => {
      if (ignored(e) || isTyping(e) || !e.clipboardData) return
      const ids = editor.selection
      if (e.type === 'paste') {
        const images = [...e.clipboardData.files].filter((f) => f.type === 'image/png' || f.type === 'image/jpeg')
        const text = e.clipboardData.getData('text/plain').replace(/\r\n?/g, '\n')
        const clip = e.clipboardData.getData(CLIP)
        if (clip) editor.paste(clip)
        else if (images.length) void drop(editor, images)
        else if (text.trim() && text !== editor.copied) editor.pasteText(text)
        else editor.paste()
      } else {
        if (!ids.length) return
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

  const off = (panel: 'left' | 'right') => hidden.ui || hidden[side(panel)]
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
    <main
      className={[
        'app',
        ...Object.entries(hidden)
          .filter(([, on]) => on)
          .map(([k]) => `no-${k.replace('Narrow', '-narrow')}`),
      ].join(' ')}
    >
      <div className="left" inert={off('left')}>
        <Edge side="left" />
        <div className="brand" title="Double-click to rename" onDoubleClick={() => setRenaming(true)} onBlur={() => setRenaming(false)}>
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
        <Tabs label="Left panel" tabs={['Layers', 'Assets'] as const} value={tab} onChange={setTab} />
        {tab === 'Layers' ? <Layers editor={editor} /> : <Assets editor={editor} />}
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
          {!overview && <Toolbar editor={editor} onPlaceImage={() => void placeImages(editor)} />}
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
          <Button variant="tool" className="palette-button" tip="Search commands, layers and pages" action="commandPalette" onClick={() => setDialog('palette')} icon="search" />
          <Button variant="tool" className="toggle" action="pageOverview" aria-pressed={overview} onClick={() => editor.toggleOverview()} icon="pages" />
          <span className="sep" />
          <Button variant="tool" action="versionHistory" onClick={() => showDialog('history')} icon="clock" />
          <Button variant="tool" action="settings" onClick={() => setDialog('settings')} icon="settings" />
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
          <Button variant="primary" tip={errors ? 'Export: shows the errors first' : 'Export every page'} action="export" onClick={quickExport}>
            Export
          </Button>
        </div>
      </header>
      <Canvas ck={ck} editor={editor} />
      <Suspense>{overview && <Overview ck={ck} editor={editor} />}</Suspense>
      <div className="right" inert={off('right')}>
        <Edge side="right" />
        {preflight ? <Preflight editor={editor} exporting={exporting} onExport={exportAs} /> : <Properties key={picked} editor={editor} />}
      </div>
      {starting && <Start editor={editor} onClose={() => setStarting(false)} />}
      {finding && <Find editor={editor} onClose={() => setFinding(false)} />}
      <Suspense>
        {dialog === 'palette' && <Palette editor={editor} onClose={() => setDialog(null)} />}
        {dialog === 'history' && <History editor={editor} onClose={() => setDialog(null)} />}
        {(dialog === 'settings' || dialog === 'help') && <Settings page={dialog === 'help' ? 'shortcuts' : 'general'} onClose={() => setDialog(null)} />}
      </Suspense>
      <Tooltip />
      {menu && (
        <ContextMenu
          anchor={() => new DOMRect(menu.x, menu.y)}
          label="Actions"
          onClose={() => setMenu(null)}
          items={MENU[menu.sub ?? (selected ? 'selected' : 'none')]
            .filter((t) => !t || t === 'Transform' || (t === 'Table' ? MENU.table : [t]).some((t) => t && t !== 'Transform' && t !== 'Table' && (!ONLY_WHEN_ABLE.has(t) || able(editor, ACTIONS[t]))))
            .map((title) => {
              if (title === 'Transform' || title === 'Table') return { label: title, run: () => setTimeout(() => setMenu({ ...menu, sub: title.toLowerCase() as 'transform' | 'table' })), keys: '›' }
              const a = title && ACTIONS[title]
              const shows = title && SHOWS[title]
              if (a && shows) return { label: shows[0], run: () => hide(shows[1]), checked: !hidden[side(shows[1])], keys: keysOf(a) }
              return a ? actionItem(editor, a) : null
            })}
        />
      )}
      {home ? (
        <Home editor={editor} onNew={() => setStarting(true)}>
          {bar}
        </Home>
      ) : (
        bar
      )}
    </main>
  )
}
