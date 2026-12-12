import { execFileSync } from 'node:child_process'
import { expect, test, STORY, addMaster, addPage, drag, exportButton, frameOnNewPage, near, open, openExample, pixels, port, screen, showPage, choose } from './util'
import { MAX_SHARE_DARK, exportPdf, expectCanvasMatchesPdf } from './pdf'

test('every page is exported and the second one matches the canvas', async ({ page }) => {
  await open(page)
  await addPage(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  for (const [name, value] of [
    ['W in mm', '120'],
    ['H in mm', '160'],
    ['Bleed in mm', '5'],
  ] as const) {
    await panel.getByRole('textbox', { name }).fill(value)
    await panel.getByRole('textbox', { name }).press('Enter')
  }
  await page.keyboard.press('Shift+1')
  await page.keyboard.press('o')
  await drag(page, await screen(page, 30, 40), await screen(page, 110, 90))
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await page.mouse.move(1, 1)
  const pdf = await expectCanvasMatchesPdf(page, 2)
  expect(
    execFileSync('mutool', ['pages', pdf])
      .toString()
      .match(/<page /g),
  ).toHaveLength(2)
})

test('a master drawn under a page matches the canvas', async ({ page }) => {
  await open(page)
  await addMaster(page)
  const canvas = (await page.getByLabel('Page canvas').boundingBox())!
  const at = (fx: number, fy: number) => [canvas.x + canvas.width * fx, canvas.y + canvas.height * fy] as const
  await page.keyboard.press('o')
  await page.mouse.move(...at(0.2, 0.7))
  await page.mouse.down()
  await page.mouse.move(...at(0.8, 0.95), { steps: 4 })
  await page.mouse.up()
  await showPage(page, 1)
  await choose(page.getByRole('complementary', { name: 'Properties' }).getByRole('combobox', { name: 'Master' }), 'A-Master')
  await page.mouse.move(1, 1)
  await expectCanvasMatchesPdf(page)
})

test('text threaded across two pages matches the canvas and reads as one story', async ({ page }) => {
  await open(page, 2000)
  const a = [20, 20, 70, 60] as const
  await frameOnNewPage(page, a)
  await page.keyboard.type(STORY)
  await page.keyboard.press('Escape')
  await page.mouse.click(...(await port(page, a, true)))
  await addPage(page)
  await page.mouse.click(...(await screen(page, 30, 100)))
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await page.mouse.move(1, 1)
  const pdf = await expectCanvasMatchesPdf(page, 3, [2, 3])
  const text = execFileSync('mutool', ['draw', '-q', '-F', 'text', '-o', '-', pdf, '2-3']).toString()
  expect(text.replace(/\s+/g, ' ')).toContain(STORY)
})

test('a layer across the spine prints on both pages of its spread and matches the canvas', async ({ page }) => {
  await open(page, 2000)
  await addPage(page)
  await addPage(page)
  await page.keyboard.press('o')
  await drag(page, await screen(page, 110, 60, 0), await screen(page, 40, 110))
  await showPage(page, 2)
  await expect(page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Ellipse', exact: true })).toHaveCount(1)
  await page.keyboard.press('Escape')
  await page.mouse.move(1, 1)
  const pdf = await expectCanvasMatchesPdf(page, 3, [2, 3])
  const trace = execFileSync('mutool', ['draw', '-F', 'trace', '-o', '-', pdf, '2-3']).toString()
  expect(trace.match(/<fill_path/g)).toHaveLength(2)
})

test('the pages of a spread show their sides of a master spread and match the canvas', async ({ page }) => {
  await open(page, 2000)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await addMaster(page)
  await page.keyboard.press('o')
  await drag(page, await screen(page, 110, 150, 0), await screen(page, 40, 200))
  await page.keyboard.press('r')
  await drag(page, await screen(page, 10, 10, 0), await screen(page, 40, 25, 0))
  for (let i = 0; i < 2; i++) {
    await addPage(page)
    await choose(panel.getByRole('combobox', { name: 'Master' }), 'A-Master')
  }
  await page.mouse.move(1, 1)
  await expectCanvasMatchesPdf(page, 2, [2, 3])
})

test('the example poster exports as the canvas shows it', { tag: '@gpu' }, async ({ page }) => {
  await openExample(page, 'poster.satz')
  await expectCanvasMatchesPdf(page, 1, [1], undefined, MAX_SHARE_DARK)
})

test('every page of the example booklet exports as the canvas shows it', { tag: '@gpu' }, async ({ page }) => {
  await openExample(page, 'booklet.satz')
  const pdf = await exportPdf(page)
  expect(
    execFileSync('mutool', ['pages', pdf])
      .toString()
      .match(/<page /g),
  ).toHaveLength(8)
  for (const spread of [[1], [2, 3], [4, 5], [6, 7], [8]] as const) {
    await showPage(page, spread[0])
    await page.mouse.move(1, 1)
    for (const n of spread) await expectCanvasMatchesPdf(page, n, spread, pdf, MAX_SHARE_DARK)
  }
})

test('the canvas still draws while the pdf is exported', async ({ page }) => {
  await open(page)
  let release!: () => void
  const held = new Promise<void>((done) => (release = done))
  await page.route('**/engine_bg*.wasm', async (route) => {
    await held
    await route.continue()
  })
  const button = await exportButton(page)
  const download = page.waitForEvent('download')
  await button.click()
  await expect(button).toBeDisabled()
  await expect(page.getByText('Exporting PDF…')).toBeVisible()

  const [x, y] = await screen(page, 23, 52)
  const accent = async () => (await pixels(page, x - 1, y - 3, 3, 7)).some((p) => near(p, [77, 124, 255]))
  await page.mouse.move(x, y - 20)
  expect(await accent()).toBe(false)
  await page.keyboard.down('Control')
  expect(await accent()).toBe(true)
  await page.keyboard.up('Control')

  release()
  await download
  await expect(button).toBeEnabled()
})
