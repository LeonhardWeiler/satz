import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, assets, exportButton, open, place, png, choose, addVariable } from './util'
import { MAX_SHARE_DARK, expectCanvasMatchesPdf, pageBox } from './pdf'

test('canvas matches the exported pdf, whose text is the text of every line', async ({ page }) => {
  await open(page)
  const pdf = await expectCanvasMatchesPdf(page)
  const text = execFileSync('mutool', ['draw', '-q', '-F', 'text', '-o', '-', pdf]).toString()
  expect(text.replace(/-\n/g, '').replace(/\s+/g, ' ')).toContain(
    'Satz sets type in the browser. The engine shapes this paragraph with harfrust, breaks it into lines with the ' +
      'Knuth-Plass algorithm and justifies every line but the last to the width of its frame. The canvas and the PDF ' +
      'draw the same glyphs from the same font.',
  )
})

test('a placed image exports as the canvas shows it', async ({ page }) => {
  await open(page)
  await page.keyboard.press('Control+a')
  await page.keyboard.press('Delete')
  const fade = (x: number, y: number) => Math.min(1, x / 60, (1199 - x) / 60, y / 60, (599 - y) / 60)
  const ramp = (x: number, y: number) => [x / 5, y / 3, 255 - x / 5].map((c) => 255 + (c - 255) * fade(x, y))
  await place(page, png('ramp.png', 1200, 600, ramp))
  await expect(page.getByRole('tree', { name: 'Layers' }).getByRole('treeitem', { name: 'ramp.png' })).toBeVisible()
  await page.keyboard.press('Escape')
  const canvas = (await page.getByLabel('Page canvas').boundingBox())!
  await page.mouse.move(canvas.x + 2, canvas.y + 2)
  await expectCanvasMatchesPdf(page)

  const go = await exportButton(page)
  const region = page.getByRole('region', { name: 'Preflight' })
  await region.getByRole('button', { name: 'Advanced output' }).click()
  for (const [name, value] of [
    ['Image resolution', '72 ppi'],
    ['JPEG quality', '75 %'],
  ] as const) {
    await region.getByRole('combobox', { name }).click()
    await page.getByRole('menuitemradio', { name: value }).click()
  }
  const download = page.waitForEvent('download')
  await go.click()
  const pdf = readFileSync(await (await download).path()).toString('latin1')
  expect(pdf).toContain('/DCTDecode')
  expect(Number(/\/Width (\d+)/.exec(pdf)![1])).toBeLessThan(1200)
})

test('draw, move, undo and redo a rectangle, draw shapes and a closed pen path, then export them', async ({ page }) => {
  await open(page)
  const canvas = (await page.getByLabel('Page canvas').boundingBox())!
  const at = (fx: number, fy: number) => [canvas.x + canvas.width * fx, canvas.y + canvas.height * fy] as const
  const layers = page.getByRole('tree', { name: 'Layers' })
  const count = (name: string) => layers.getByRole('button', { name, exact: true })
  const rects = count('Rectangle')
  const x = page.getByRole('region', { name: 'Layout' }).getByTitle('X in mm').getByRole('textbox')
  const drag = async (from: readonly [number, number], to: readonly [number, number]) => {
    await page.mouse.move(...from)
    await page.mouse.down()
    await page.mouse.move(...to, { steps: 4 })
    await page.mouse.up()
  }
  await expect(rects).toHaveCount(2)

  const cx = canvas.x + canvas.width / 2
  const cy = canvas.y + canvas.height / 2
  await page.keyboard.press('r')
  await drag([cx - 60, cy - 40], [cx + 20, cy + 40])
  await expect(rects).toHaveCount(3)
  const drawn = await x.inputValue()
  await drag([cx - 20, cy], [cx + 40, cy])
  await expect(x).not.toHaveValue(drawn)
  await page.keyboard.press('Control+z')
  await expect(x).toHaveValue(drawn)
  await page.keyboard.press('Control+z')
  await expect(rects).toHaveCount(2)
  await page.keyboard.press('Control+Shift+z')
  await expect(rects).toHaveCount(3)
  await page.keyboard.press('Escape')

  const names = ['Ellipse', 'Line', 'Star', 'Vector']
  const before = await Promise.all(names.map(async (n) => [n, await count(n).count()] as const))
  await page.keyboard.press('o')
  await drag(at(0.35, 0.45), at(0.45, 0.55))
  await page.keyboard.press('l')
  await drag(at(0.5, 0.45), at(0.6, 0.55))
  await page.getByRole('button', { name: 'Shape tools' }).click()
  await page.getByRole('menuitemradio', { name: /Star/ }).click()
  await drag(at(0.35, 0.6), at(0.45, 0.7))

  await page.keyboard.press('p')
  await page.mouse.click(...at(0.5, 0.6))
  await drag(at(0.65, 0.62), at(0.68, 0.7))
  await page.mouse.click(...at(0.55, 0.72))
  await page.mouse.click(...at(0.5, 0.6))

  for (const [name, k] of before) await expect(count(name)).toHaveCount(k + 1)
  await page.keyboard.press('Escape')
  await page.mouse.move(canvas.x + 2, canvas.y + 2)
  await expectCanvasMatchesPdf(page)
})

test('marquee, group, enter the group and undo', async ({ page }) => {
  await open(page)
  const canvas = (await page.getByLabel('Page canvas').boundingBox())!
  const at = (fx: number, fy: number) => [canvas.x + canvas.width * fx, canvas.y + canvas.height * fy] as const
  const title = page.getByRole('complementary', { name: 'Properties' }).getByRole('heading', { level: 2 })
  const groups = page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Group', exact: true })

  await page.mouse.move(...at(0.2, 0.45))
  await page.mouse.down()
  await page.mouse.move(...at(0.6, 0.8), { steps: 5 })
  await page.mouse.up()
  await expect(title).toHaveText('2 layers')
  await page.keyboard.press('Control+g')
  await expect(title).toHaveText('Group')
  await expect(groups).toHaveCount(1)
  await page.mouse.dblclick(...at(0.5, 0.5))
  await expect(title).toHaveText(/^Satz sets type/)
  await page.keyboard.press('Escape')
  await expect(title).toHaveText('Group')
  await page.keyboard.press('Control+z')
  await expect(groups).toHaveCount(0)
})

test('a cmyk document exports cmyk and spot colors and matches the canvas', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const rects = page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true })
  await choose(panel.getByRole('combobox', { name: 'Color mode' }), 'CMYK')

  await assets(page)
  await page.getByRole('region', { name: 'Swatches' }).getByRole('button', { name: 'Add swatch' }).click()
  const editor = page.getByRole('dialog', { name: 'Edit swatch' })
  await editor.getByRole('textbox', { name: 'Name' }).fill('HKS 43')
  await editor.getByRole('checkbox', { name: 'Spot color' }).check()
  const ink = async (dialog: typeof editor, values: number[]) => {
    for (const [i, name] of ['Cyan', 'Magenta', 'Yellow', 'Black'].entries()) {
      await dialog.getByRole('textbox', { name }).fill(String(values[i]))
      await dialog.getByRole('textbox', { name }).press('Enter')
    }
  }
  await ink(editor, [100, 60, 0, 0])
  await page.keyboard.press('Escape')

  await page.getByRole('tab', { name: 'Layers' }).click()
  await rects.last().click()
  await panel.getByRole('button', { name: 'Fill color' }).click()
  await ink(page.getByRole('dialog', { name: 'Fill color' }), [0, 100, 100, 0])
  await page.keyboard.press('Escape')
  await rects.first().click()
  await panel.getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  await picker.getByRole('tab', { name: 'Swatches' }).click()
  await picker.getByRole('option', { name: 'HKS 43' }).click()
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Document')
  await page.mouse.move(1, 1)

  const pdf = await expectCanvasMatchesPdf(page, 1, [1], undefined, MAX_SHARE_DARK)
  const trace = execFileSync('mutool', ['draw', '-F', 'trace', '-o', '-', pdf]).toString()
  expect(trace).toContain('colorspace="DeviceCMYK" color="0 1 1 0"')
  expect(trace).toContain('colorspace="Separation(DeviceCMYK,HKS 43)" color="1"')
})

test('each preset exports as its standard', async ({ page }) => {
  await open(page)
  const go = await exportButton(page)
  const panel = page.getByRole('region', { name: 'Preflight' })
  const save = async () => {
    const pdf = join(mkdtempSync(join(tmpdir(), 'satz-')), 'satz.pdf')
    const download = page.waitForEvent('download')
    await go.click()
    await (await download).saveAs(pdf)
    return pdf
  }
  const preset = panel.getByRole('combobox', { name: 'Preset' })
  const show = (pdf: string) => execFileSync('mutool', ['show', '-b', pdf, 'trailer/Root/OutputIntents/1']).toString()
  const trace = (pdf: string) => execFileSync('mutool', ['draw', '-F', 'trace', '-o', '-', pdf]).toString()
  await expect(preset).toHaveText('PDF/X-4, print')
  await preset.click()
  await expect(page.getByRole('menuitemradio', { name: 'PDF/X-1a, print, CMYK documents only' })).toBeDisabled()
  await page.keyboard.press('Escape')

  const x4 = await save()
  expect(show(x4)).toContain('/S /GTS_PDFX')
  expect(readFileSync(x4).toString('latin1')).toContain('/GTS_PDFXVersion(PDF/X-4)')
  expect(execFileSync('mutool', ['pages', x4, '1']).toString()).toContain('<BleedBox')

  await choose(preset, 'PDF, screen')
  await panel.getByRole('button', { name: 'Advanced output' }).click()
  await expect(panel.getByRole('combobox', { name: 'Image resolution' })).toHaveText(/150 ppi/)
  await expect(panel.getByRole('checkbox', { name: 'Crop marks' })).toHaveCount(0)
  const screen = await save()
  const boxes = execFileSync('mutool', ['pages', screen, '1']).toString()
  expect(pageBox(boxes, 'MediaBox')).toEqual(pageBox(boxes, 'TrimBox'))
  expect(readFileSync(screen).toString('latin1')).not.toContain('GTS_PDFX')

  await page.keyboard.press('Escape')
  await choose(page.getByRole('complementary', { name: 'Properties' }).getByRole('combobox', { name: 'Color mode' }), 'CMYK')
  await exportButton(page)
  await choose(preset, 'PDF/X-1a, print')
  await panel.getByRole('button', { name: 'Advanced output' }).click()
  await panel.getByRole('checkbox', { name: 'Crop marks' }).uncheck()
  await panel.getByRole('checkbox', { name: /Include \d+ mm bleed/ }).uncheck()
  const x1a = await save()
  expect(show(x1a)).toContain('/S /GTS_PDFX')
  expect(readFileSync(x1a).toString('latin1')).toContain('/GTS_PDFXConformance(PDF/X-1a:2003)')
  const x1aBoxes = execFileSync('mutool', ['pages', x1a, '1']).toString()
  expect(pageBox(x1aBoxes, 'MediaBox')).toEqual(pageBox(x1aBoxes, 'TrimBox'))
  expect(trace(x1a)).not.toContain('colorspace="DeviceRGB"')
  expect(trace(x1a)).toContain('colorspace="DeviceCMYK"')
})

test('an auto layout frame with a color variable in a second mode matches the canvas', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const layers = page.getByRole('tree', { name: 'Layers' })
  const dialog = await addVariable(page, 'Color')
  await dialog.getByRole('button', { name: 'Add mode' }).click()
  await dialog.getByRole('button', { name: 'Color 1 in Mode 2' }).click()
  const hex = page.getByRole('dialog', { name: 'Color 1 in Mode 2' }).getByRole('textbox', { name: 'Hex' })
  await hex.fill('2c9f5a')
  await hex.press('Enter')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')

  await page.getByRole('tab', { name: 'Layers' }).click()
  await layers.getByRole('button', { name: 'Frame', exact: true }).click()
  await page.keyboard.press('Shift+A')
  await choose(panel.getByRole('combobox', { name: 'Mode', exact: true }), 'Mode 2')
  await panel.getByRole('textbox', { name: 'Top padding in mm' }).fill('4')
  await panel.getByRole('textbox', { name: 'Top padding in mm' }).press('Enter')
  await layers.getByRole('button', { name: 'Rectangle', exact: true }).first().click()
  await page.keyboard.press('Control+d')
  await panel.getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  await picker.getByRole('tab', { name: 'Swatches' }).click()
  await picker.getByRole('option', { name: 'Color 1' }).click()
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Document')
  await page.mouse.move(1, 1)
  await expectCanvasMatchesPdf(page)
})

test('formatted text matches the canvas', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page
    .getByRole('tree', { name: 'Layers' })
    .getByRole('button', { name: /^Satz sets type/ })
    .click()
  for (const [name, value] of [
    ['W in mm', '110'],
    ['Font size in pt', '13'],
    ['Line height in pt', '21'],
  ] as const) {
    await panel.getByRole('textbox', { name }).fill(value)
    await panel.getByRole('textbox', { name }).press('Enter')
  }
  await panel.getByRole('radio', { name: 'Align right' }).click()
  await panel.getByRole('button', { name: 'Type options' }).click()
  const options = page.getByRole('dialog', { name: 'Type options' })
  const commit = async (name: string, value: string) => {
    await options.getByRole('textbox', { name }).fill(value)
    await options.getByRole('textbox', { name }).press('Enter')
  }
  await commit('Letter spacing in %', '4')
  await options.getByRole('tab', { name: 'Paragraph' }).click()
  await commit('Space after in pt', '8')
  await choose(options.getByRole('combobox', { name: 'Hyphenation language' }), 'German')
  await page.keyboard.press('Escape')
  await panel.getByRole('region', { name: 'Text frame' }).getByRole('button', { name: 'Frame options' }).click()
  await panel.getByRole('button', { name: 'Inset of each side' }).click()
  for (const [name, value] of [
    ['Top inset in mm', '3'],
    ['Columns', '2'],
    ['Gutter in mm', '4'],
    ['Baseline grid in pt', '21'],
  ] as const) {
    await panel.getByRole('textbox', { name }).fill(value)
    await panel.getByRole('textbox', { name }).press('Enter')
  }
  await panel.getByRole('radio', { name: 'Align middle' }).click()
  await page.keyboard.press('Escape')
  await page.mouse.move(1, 1)
  const pdf = await expectCanvasMatchesPdf(page)
  const trace = execFileSync('mutool', ['draw', '-F', 'trace', '-o', '-', pdf]).toString()
  expect(trace.split('glyph="hyphen"').length - 1).toBeGreaterThan(1)
})
