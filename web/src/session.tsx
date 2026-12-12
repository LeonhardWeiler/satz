import { exportTarget } from './App.logic'
import { FOCUSABLE, Keys } from './controls'
import { SHOWN, type Dialog, type Editor } from './editor'
import { download, exportFile, save } from './file'
import { matches, NARROW } from './media'
import { isError, type Format } from './Preflight'

export type Panel = 'left' | 'right' | 'ui' | 'rulers'

const REGIONS = ['.bar', '.left', '.overview, .canvas', '.right']
const reachable = (e: HTMLElement) => !e.closest('[inert]') && e.checkVisibility()

export function cycleFocus(back: boolean) {
  const at = REGIONS.findIndex((s) => document.activeElement?.closest(s))
  const from = at < 0 ? (back ? 0 : REGIONS.length - 1) : at
  const order = back ? [...REGIONS.slice(from), ...REGIONS.slice(0, from)].reverse() : [...REGIONS.slice(from + 1), ...REGIONS.slice(0, from + 1)]
  for (const s of order) {
    const r = [...document.querySelectorAll<HTMLElement>(s)].find(reachable)
    if (!r) continue
    const entries = ['[role=tree] [tabindex="0"]', '[role=tab][aria-selected=true]', FOCUSABLE]
    const f = r.matches('canvas') ? r : entries.flatMap((s) => [...r.querySelectorAll<HTMLElement>(s)]).find(reachable)
    if (f) return f.focus()
  }
}

export const side = (panel: Panel, narrow = matches(NARROW)): keyof typeof SHOWN => (narrow && (panel === 'left' || panel === 'right') ? `${panel}Narrow` : panel)

export function showDialog(editor: Editor, dialog: Dialog) {
  if (dialog === 'history') {
    editor.finishPen(false)
    editor.stopEditing()
  }
  editor.set({ dialog })
}

export function showPanel(editor: Editor, panel: 'left' | 'right', tab = editor.tab) {
  editor.set({ hidden: { ...editor.hidden, ui: false, [side(panel)]: false }, tab })
}

export function togglePanel(editor: Editor, panel: Panel) {
  const key = side(panel)
  if (panel === 'ui')
    editor.say(
      editor.hidden.ui ? (
        ''
      ) : (
        <>
          <Keys keys="Shift W" /> shows the interface again
        </>
      ),
    )
  editor.set({ hidden: { ...editor.hidden, [key]: !editor.hidden[key] } })
}

const titleOf = (editor: Editor) => editor.file.name.replace(/\.satz$/, '')

export function exportAs(editor: Editor, format: Format, pages: number[]) {
  if (editor.exporting) return
  const title = titleOf(editor)
  const { kind, file, type, done } = exportTarget(title, format, pages, editor.snapshot.pages.length)
  editor.set({ exporting: true, format })
  editor.say(`Exporting ${kind}…`)
  exportFile(editor, format === 'png' || format === 'jpeg' ? { type: `image/${format}`, ppi: editor.snapshot.rasterPpi, title, pages } : { type: `application/${format}`, title, pages })
    .then(
      (bytes) => {
        download(bytes, file, type)
        editor.say(done)
      },
      (e: unknown) => editor.fail(`Could not export the ${kind}: ${(e as Error).message}. Reload the page and try again.`),
    )
    .finally(() => editor.set({ exporting: false }))
}

export function quickExport(editor: Editor) {
  if (!editor.snapshot.preflight.some(isError))
    return exportAs(
      editor,
      editor.format,
      editor.snapshot.pages.map((_, i) => i),
    )
  if (!editor.preflight) editor.togglePreflight()
  editor.set({ hidden: { ...editor.hidden, [side('right')]: false, ui: false } })
  requestAnimationFrame(() => document.querySelector<HTMLElement>('.pf-go')?.focus())
}

export function saveFile(editor: Editor, as: boolean) {
  const name = editor.file.name
  editor.say('Saving…')
  save(editor, as).then(
    () => editor.say(`Saved ${editor.file.name}.`),
    (e: unknown) =>
      (e as Error).name === 'AbortError'
        ? editor.say('')
        : editor.fail(
            <>
              Could not save {name}: {(e as Error).message}. Try Save as <Keys keys="Ctrl Shift S" />
            </>,
          ),
  )
}
