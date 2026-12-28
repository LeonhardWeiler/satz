import { readFile } from 'node:fs/promises'
import { type FileChooser, type Page } from '@playwright/test'
import { expect, test, addPage, autosaved, drawn, exportButton, open, pageCount, screen } from './util'

async function save(page: Page, name = 'Untitled.satz') {
  const download = page.waitForEvent('download')
  await page.keyboard.press('Control+s')
  const file = await download
  expect(file.suggestedFilename()).toBe(name)
  return { name: file.suggestedFilename(), mimeType: 'application/x-satz', buffer: await readFile(await file.path()) }
}

async function choose(page: Page, files: Parameters<FileChooser['setFiles']>[0]) {
  const chooser = page.waitForEvent('filechooser')
  await page.keyboard.press('Control+o')
  await (await chooser).setFiles(files)
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as Partial<Record<'showSaveFilePicker' | 'showOpenFilePicker', unknown>>
    delete w.showSaveFilePicker
    delete w.showOpenFilePicker
  })
  await open(page)
  await expect(page).toHaveTitle('Untitled.satz - Satz')
})

test('a reload keeps the document and its unsaved mark', async ({ page }) => {
  await addPage(page)
  await expect(page).toHaveTitle('* Untitled.satz - Satz')
  await autosaved(page)
  await page.reload()
  await pageCount(page, 2)
  await expect(page).toHaveTitle('* Untitled.satz - Satz')
})

test('an autosave after the first adds only the change and a reload takes it in', async ({ page }) => {
  await addPage(page)
  await autosaved(page)
  await addPage(page)
  const updates = () =>
    page.evaluate(
      () =>
        new Promise<number>((done) => {
          const r = indexedDB.open('satz')
          r.onsuccess = () => {
            const count = r.result
              .transaction('files')
              .objectStore('files')
              .count(IDBKeyRange.bound([location.hash.slice(1), 0], [location.hash.slice(1), Infinity]))
            count.onsuccess = () => {
              done(count.result)
              r.result.close()
            }
          }
        }),
    )
  await expect.poll(updates).toBe(1)
  await page.reload()
  await pageCount(page, 3)
})

test('a project that does not load says so and shows the projects', async ({ page }) => {
  test.info().annotations.push({ type: 'errors' })
  await addPage(page)
  await autosaved(page)
  await page.evaluate(
    () =>
      new Promise((done) => {
        const r = indexedDB.open('satz')
        r.onsuccess = () => {
          const files = r.result.transaction('files', 'readwrite').objectStore('files')
          const id = location.hash.slice(1)
          files.get(id).onsuccess = (e) => {
            const put = files.put({ ...(e.target as IDBRequest).result, bytes: new Uint8Array([1, 2, 3]) }, id)
            put.onsuccess = () => done(r.result.close())
          }
        }
      }),
  )
  await page.reload()
  await expect(page.locator('.status')).toHaveText(/Could not open Untitled.satz/)
  await expect(page.getByRole('dialog', { name: 'Projects' })).toBeVisible()
})

test('a second tab does not autosave, warns before it closes with edits and autosaves once the first tab closes', async ({ page, context }) => {
  await addPage(page)
  await autosaved(page)
  const other = await context.newPage()
  await other.goto('')
  await expect(other.locator('.status')).toHaveText(/Satz is open in another tab/)
  await open(other)
  await expect(other.getByText('Not autosaving')).toBeVisible()
  await addPage(other)
  const asked = other.waitForEvent('dialog')
  await other.close({ runBeforeUnload: true })
  const dialog = await asked
  expect(dialog.type()).toBe('beforeunload')
  await dialog.dismiss()
  await page.close()
  await expect(other.getByText('Not autosaving')).toBeHidden()
  await autosaved(other)
})

test('a tab that takes over autosave keeps what the first tab saved after it opened the project, and its own edits', async ({ page, context }) => {
  await addPage(page)
  await autosaved(page)
  const other = await context.newPage()
  await other.setViewportSize({ width: 1448, height: 1160 })
  await other.goto(page.url())
  await pageCount(other, 2)
  await page.bringToFront()
  await addPage(page)
  await autosaved(page)
  await other.bringToFront()
  await addPage(other)
  await page.close()
  await pageCount(other, 4)
  await autosaved(other)
  await other.reload()
  await pageCount(other, 4)
})

test('the first autosave asks the browser to keep the projects, and the projects screen says while it does not', async ({ page }) => {
  const kept = () => page.evaluate(() => navigator.storage.persisted())
  const note = page.getByText('The browser may delete these projects')
  await autosaved(page, false)
  await page.getByRole('button', { name: 'Projects' }).click()
  await expect(note).toBeVisible()
  await page.keyboard.press('Escape')
  await page.addInitScript(() => {
    let kept = false
    navigator.storage.persisted = () => Promise.resolve(kept)
    navigator.storage.persist = () => Promise.resolve((kept = true))
  })
  await page.reload()
  await expect(page.getByLabel('Zoom')).not.toHaveText('0%')
  expect(await kept()).toBe(false)
  await addPage(page)
  await expect.poll(kept).toBe(true)
  await page.getByRole('button', { name: 'Projects' }).click()
  await expect(page.getByRole('list', { name: 'Recent' }).getByRole('button', { name: /^Untitled/ })).toBeVisible()
  await expect(note).toHaveCount(0)
})

const openDb = (page: Page, version: number) =>
  page.evaluate(
    (version) =>
      new Promise<void>((done, fail) => {
        const r = indexedDB.open('satz', version)
        r.onsuccess = () => done()
        r.onerror = () => fail(r.error!)
      }),
    version,
  )

test('a tab lets a newer version upgrade the database, saves its edits before and says it no longer autosaves', async ({ page, context }) => {
  await autosaved(page, false)
  const newer = await context.newPage()
  await newer.goto('/favicon.svg')
  await addPage(page)
  await openDb(newer, 5)
  await expect(page.getByText('Satz was updated in another tab')).toBeVisible()
  await expect(page.getByText('Not autosaving')).toBeVisible()
  await autosaved(page)
})

test('a start that waits for a tab with an older database says so and goes on once that tab closes', async ({ page, context }) => {
  const older = await context.newPage()
  await older.goto('/favicon.svg')
  await page.goto('about:blank')
  await older.evaluate(() => void indexedDB.deleteDatabase('satz'))
  await openDb(older, 3)
  await page.goto('/')
  await expect(page.getByRole('alert')).toContainText('Close the other Satz tabs')
  await older.close()
  await expect(page.getByRole('dialog', { name: 'Projects' })).toBeVisible()
})

test('a reloaded document has nothing to undo', async ({ page }) => {
  await addPage(page)
  await autosaved(page)
  await page.reload()
  await pageCount(page, 2)
  await page.keyboard.press('Control+z')
  await drawn(page)
  await pageCount(page, 2)
})

test('saving downloads the file and clears the unsaved mark', async ({ page }) => {
  await addPage(page)
  await save(page)
  await expect(page).toHaveTitle('Untitled.satz - Satz')
})

test('a double click beside the name renames the document but not its extension for the next save', async ({ page }) => {
  const box = (await page.getByRole('heading', { name: 'Untitled.satz' }).boundingBox())!
  await page.mouse.dblclick(box.x + box.width + 20, box.y + box.height / 2)
  const input = page.getByRole('textbox', { name: 'Document name' })
  await expect(input).toHaveValue('Untitled')
  await input.fill('Report')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: 'Report.satz' })).toBeVisible()
  await expect(page).toHaveTitle('* Report.satz - Satz')
  await save(page, 'Report.satz')
  await expect(page).toHaveTitle('Report.satz - Satz')
})

test('opening a file replaces the document with it', async ({ page }) => {
  await addPage(page)
  const file = await save(page)
  await addPage(page)
  await choose(page, file)
  await expect(page).toHaveTitle('Untitled.satz - Satz')
  await pageCount(page, 2)
})

test('a file that is not a Satz document is not opened and says why', async ({ page }) => {
  await addPage(page)
  await choose(page, { name: 'notes.satz', mimeType: 'application/octet-stream', buffer: Buffer.from('notes') })
  await expect(page.getByText('Could not open notes.satz: not a Satz document. Choose a .satz file saved by Satz, an SVG, a PDF or a Figma file.')).toBeVisible()
  await pageCount(page, 2)
})

test('a dropped document opens and a dropped image is placed with a click', async ({ page }) => {
  await addPage(page)
  const file = await save(page)
  await addPage(page)
  const image = await readFile(new URL('../../examples/earthrise.jpg', import.meta.url))
  const dropFile = async (name: string, bytes: Buffer) => {
    await page.evaluate(
      ([name, bytes]) => {
        const dataTransfer = new DataTransfer()
        dataTransfer.items.add(new File([new Uint8Array(bytes)], name))
        document.querySelector('.canvas')!.dispatchEvent(new DragEvent('drop', { dataTransfer, bubbles: true, cancelable: true }))
      },
      [name, [...bytes]] as const,
    )
  }
  await dropFile(file.name, file.buffer)
  await expect(page).toHaveTitle('Untitled.satz - Satz')
  await pageCount(page, 2)
  await dropFile('earthrise.jpg', image)
  const [x, y] = await screen(page, 74, 105)
  await page.mouse.click(x, y)
  await expect(page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'earthrise.jpg' })).toBeVisible()
})

test('a page that opened Satz hands over one document, which opens after a question', async ({ page, baseURL }) => {
  const { buffer } = await save(page)
  await page.route('http://localhost/', (r) => r.fulfill({ contentType: 'text/html', body: '' }))
  await page.goto('http://localhost/')
  const popup = page.waitForEvent('popup')
  await page.evaluate((url) => {
    const satz = window.open(url)!
    const ready = () => new Promise<void>((done) => addEventListener('message', (e) => e.source === satz && e.data === 'satz-ready' && done()))
    Object.assign(window, { satz, ready, first: ready() })
  }, baseURL!)
  const satz = await popup
  const hand = () =>
    page.evaluate(
      (bytes) => {
        const { satz } = window as unknown as { satz: Window }
        for (const name of ['font.ttf', 'handed.satz', 'second.satz']) satz.postMessage(new File([new Uint8Array(bytes)], name), '*')
      },
      [...buffer],
    )
  const question = satz.locator('.ask')
  await page.evaluate(() => (window as unknown as { first: Promise<void> }).first)
  await satz.evaluate(() => postMessage(new File([], 'stranger.satz'), '*'))
  await hand()
  await expect(question).toHaveCount(1)
  await expect(question).toContainText('Let http://localhost open handed.satz?')
  await question.getByRole('button', { name: 'Cancel' }).click()
  await expect(question).toHaveCount(0)
  await expect(satz.getByRole('dialog', { name: 'Projects' })).toBeVisible()
  const again = page.evaluate(() => (window as unknown as { ready: () => Promise<void> }).ready())
  await satz.reload()
  await again
  await hand()
  await question.getByRole('button', { name: 'Open' }).click()
  await expect(satz).toHaveTitle('handed.satz - Satz')
})

test('an image dropped on the projects screen is refused with what the screen takes', async ({ page }) => {
  await page.getByRole('button', { name: 'Projects' }).click()
  await expect(page.getByRole('dialog', { name: 'Projects' })).toBeVisible()
  await page.evaluate(() => {
    const dataTransfer = new DataTransfer()
    dataTransfer.items.add(new File([new Uint8Array([1])], 'photo.png'))
    document.body.dispatchEvent(new DragEvent('drop', { dataTransfer, bubbles: true, cancelable: true }))
  })
  await expect(page.locator('.status')).toHaveText(/Could not use photo\.png\. Drop a \.satz document, an SVG, PDF or Figma file/)
})

test('an autosave the browser refuses says so', async ({ page }) => {
  await page.evaluate(() => {
    IDBObjectStore.prototype.put = () => {
      throw new DOMException('the disk is full', 'QuotaExceededError')
    }
  })
  await addPage(page)
  await expect(page.getByText('Autosave failed: the disk is full. Save the file with Ctrl+S.')).toBeVisible()
  await expect(page.getByText('Not autosaving')).toBeVisible()
})

test('an export worker that breaks says the export failed', { annotation: { type: 'errors' } }, async ({ page }) => {
  await page.route(/exportWorker[^/]*\.js$/, (r) => r.fulfill({ contentType: 'text/javascript', body: "onmessage = () => { throw new Error('trap') }" }))
  await open(page)
  await (await exportButton(page)).click()
  await expect(page.getByText(/^Could not export the PDF: .*trap/)).toBeVisible()
})

test('an export worker that fails at startup is replaced by the next export', { annotation: { type: 'errors' } }, async ({ page }) => {
  let first = true
  await page.route(/exportWorker[^/]*\.js$/, (r) => {
    if (!first) return r.continue()
    first = false
    return r.fulfill({ contentType: 'text/javascript', body: "console.log('boot'); throw new Error('boot')" })
  })
  const booted = page.waitForEvent('worker').then((w) => w.waitForEvent('console'))
  await open(page)
  await booted
  const download = page.waitForEvent('download')
  await (await exportButton(page)).click()
  expect((await download).suggestedFilename()).toMatch(/\.pdf$/)
})

test('an svg opens as a project of its layers and places into a document', async ({ page }) => {
  const svg = {
    name: 'logo.svg',
    mimeType: 'image/svg+xml',
    buffer: Buffer.from(
      '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect x="10" y="10" width="80" height="80" fill="#f00"/><filter id="f"><feTurbulence/></filter><circle cx="150" cy="50" r="40" fill="#00f" filter="url(#f)"/></svg>',
    ),
  }
  await choose(page, svg)
  await expect(page).toHaveTitle(/logo\.satz - Satz/)
  const layers = page.getByRole('tree', { name: 'Layers' })
  await expect(layers.getByRole('treeitem', { name: 'logo' })).toHaveCount(1)
  await expect(page.locator('.status')).toHaveText('Not kept from logo.svg: filters.')
  const chooser = page.waitForEvent('filechooser')
  await page.keyboard.press('Control+Shift+K')
  await (await chooser).setFiles(svg)
  await expect(layers.getByRole('treeitem', { name: 'logo' })).toHaveCount(2)
})

test('a figma file opens with a page for each of its frames', async ({ page }) => {
  await choose(page, `${import.meta.dirname}/../../engine/testdata/structure.fig`)
  await expect(page).toHaveTitle(/structure\.satz - Satz/)
  await pageCount(page, 2)
})

test('the input behind a file chooser outlives a garbage collection', async ({ page }) => {
  await page.evaluate(() => {
    HTMLInputElement.prototype.click = function () {
      Object.assign(window, { picking: new WeakRef(this) })
    }
  })
  await page.keyboard.press('Control+o')
  await page.requestGC()
  expect(await page.evaluate(() => (window as unknown as { picking: WeakRef<HTMLInputElement> }).picking.deref()?.type)).toBe('file')
})
