import { type Locator, type Page } from '@playwright/test'
import { expect, test, addVariable, assets, colors, near, open, pixels, screen, choose, type RGB } from './util'

test('modes and variables are made with the plus and edited in a popover', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('tabpanel', { name: 'Assets' })
  const edit = await addVariable(page, 'Color')
  await expect(panel.getByRole('textbox', { name: 'Collection name' })).toHaveCount(0)
  const name = edit.getByRole('textbox', { name: 'Variable name' })
  await expect(name).toHaveValue('Color 1')
  await name.fill('Brand')
  await name.press('Enter')
  const brand = page.getByRole('dialog', { name: 'Edit Brand' })
  await brand.getByRole('button', { name: 'Add mode' }).click()
  await expect(brand.getByRole('textbox', { name: 'Mode name' })).toHaveCount(2)
  await expect(brand.getByRole('textbox', { name: 'Mode name' }).last()).toHaveValue('Mode 2')

  await brand.getByRole('button', { name: 'Brand in Mode 2' }).click()
  const picker = page.getByRole('dialog', { name: 'Brand in Mode 2' })
  await picker.getByRole('textbox', { name: 'Hex' }).fill('ff0000')
  await picker.getByRole('textbox', { name: 'Hex' }).press('Enter')
  await page.keyboard.press('Escape')
  await expect(picker).toBeHidden()
  await expect(brand).toBeVisible()
  await expect(brand.getByRole('button', { name: 'Brand in Mode 2' }).locator('.chip')).toHaveCSS('--color', '#ff0000ff')
  await brand.getByRole('button', { name: 'Brand in Mode 2' }).click()
  await brand.getByRole('heading', { name: 'Edit variable' }).click()
  await expect(picker).toBeHidden()
  await expect(brand).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(brand).toBeHidden()

  const number = await addVariable(page, 'Number')
  const size = number.getByRole('textbox', { name: 'Number 1 in Mode 1' })
  await size.fill('4')
  await size.press('Enter')
  await expect(size).toHaveValue('4')
  await page.keyboard.press('Control+z')
  await expect(size).toHaveValue('0')
  await page.keyboard.press('Control+Shift+z')
  await expect(size).toHaveValue('4')
  await expect(number.getByRole('textbox', { name: 'Number 1 in Mode 2' })).toHaveValue('0')
  await page.keyboard.press('Escape')
  await expect(number).toBeHidden()
  await page.keyboard.press('Control+z')
  await panel.getByRole('button', { name: /^Number 1/ }).click()
  await expect(size).toHaveValue('0')
  await page.keyboard.press('Escape')
  await panel.getByRole('button', { name: 'Delete Number 1' }).click()
  await expect(panel.getByRole('button', { name: /^Number 1/ })).toHaveCount(0)
  await expect(panel.getByRole('button', { name: /^Brand/ })).toHaveCount(1)
})

test('a font variable sets the font of a text in the mode of its page', async ({ page }) => {
  await open(page)
  const chooser = page.waitForEvent('filechooser')
  await assets(page)
  await page.getByRole('region', { name: 'Fonts' }).getByRole('button', { name: 'Add font' }).click()
  await page.getByRole('menuitem', { name: 'Font files…' }).click()
  await (await chooser).setFiles(new URL('../../engine/fonts/DMMono-Regular.ttf', import.meta.url).pathname)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const edit = await addVariable(page, 'Font')
  await edit.getByRole('button', { name: 'Add mode' }).click()
  await choose(edit.getByRole('combobox', { name: 'Font 1 in Mode 2', exact: true }), 'DM Mono Regular')
  await page.keyboard.press('Escape')
  await expect(edit).toBeHidden()
  await choose(panel.getByRole('combobox', { name: 'Mode', exact: true }), 'Mode 2')

  await page.getByRole('tab', { name: 'Layers' }).click()
  await page
    .getByRole('tree', { name: 'Layers' })
    .getByRole('button', { name: /^Satz sets type/ })
    .click()
  await panel.getByRole('button', { name: 'Apply variable to Font', exact: true }).click()
  await page.getByRole('listbox', { name: 'Font variables' }).getByRole('option', { name: 'Font 1' }).click()
  await expect(panel.getByRole('button', { name: 'Font: Font 1' })).toBeVisible()
  await panel.getByRole('button', { name: 'Detach variable from Font', exact: true }).click()
  await expect(panel.getByRole('combobox', { name: 'Font', exact: true })).toHaveText('DM Mono')
})

async function theme(page: Page) {
  const dialog = await addVariable(page, 'Color')
  await dialog.getByRole('button', { name: 'Add mode' }).click()
  for (const [mode, hex] of [
    ['Mode 1', 'ff0000'],
    ['Mode 2', '0000ff'],
  ] as const) {
    await dialog.getByRole('button', { name: `Color 1 in ${mode}` }).click()
    const hexField = page.getByRole('dialog', { name: `Color 1 in ${mode}` }).getByRole('textbox', { name: 'Hex' })
    await hexField.fill(hex)
    await hexField.press('Enter')
    await page.keyboard.press('Escape')
  }
  await page.keyboard.press('Escape')
  await expect(dialog).toBeHidden()
}

test('a fill bound to a color variable follows the mode of its frame and page', async ({ page }) => {
  await open(page)
  await theme(page)
  const layers = page.getByRole('tree', { name: 'Layers' })
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const bind = async (layer: Locator) => {
    await layer.click()
    await panel.getByRole('button', { name: 'Fill color' }).click()
    const picker = page.getByRole('dialog', { name: 'Fill color' })
    await picker.getByRole('tab', { name: 'Swatches' }).click()
    await picker.getByRole('option', { name: 'Color 1' }).click()
    await expect(picker).toBeHidden()
  }
  const rects = layers.getByRole('button', { name: 'Rectangle', exact: true })
  await page.getByRole('tab', { name: 'Layers' }).click()
  await bind(rects.last())
  await bind(rects.first())
  await expect(panel.getByText('Color 1')).toBeVisible()
  const shown = async () => colors(page, [await screen(page, 74, 7), await screen(page, 100, 185)])
  const expectColors = async (top: RGB, inFrame: RGB) => {
    const [a, b] = await shown()
    expect(near(a, top) && near(b, inFrame), `${a.join()} ${b.join()}`).toBe(true)
  }
  const red: RGB = [255, 0, 0]
  const blue: RGB = [0, 0, 255]
  await expectColors(red, red)

  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await choose(panel.getByRole('combobox', { name: 'Mode', exact: true }), 'Mode 2')
  await expectColors(blue, blue)

  await layers.getByRole('button', { name: 'Frame', exact: true }).click()
  const frameMode = panel.getByRole('combobox', { name: 'Mode', exact: true })
  await expect(frameMode).toHaveText('Variable modeAuto (Mode 2)')
  await choose(frameMode, 'Mode 1')
  await expectColors(blue, red)
})

test('a number variable binds to width and detaches with the value of the current mode', async ({ page }) => {
  await open(page)
  const dialog = await addVariable(page, 'Number')
  await dialog.getByRole('button', { name: 'Add mode' }).click()
  for (const [mode, v] of [
    ['Mode 1', '10'],
    ['Mode 2', '20'],
  ] as const) {
    await dialog.getByRole('textbox', { name: `Number 1 in ${mode}` }).fill(v)
    await dialog.getByRole('textbox', { name: `Number 1 in ${mode}` }).press('Enter')
  }
  await page.keyboard.press('Escape')

  const panel = page.getByRole('complementary', { name: 'Properties' })
  await choose(panel.getByRole('combobox', { name: 'Mode', exact: true }), 'Mode 2')
  await page.getByRole('tab', { name: 'Layers' }).click()
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Apply variable to W' }).click()
  await page.getByRole('listbox', { name: 'Number variables' }).getByRole('option', { name: 'Number 1' }).click()
  await expect(panel.getByRole('textbox', { name: 'W in mm' })).toHaveCount(0)
  await expect(panel.getByRole('button', { name: 'W: Number 1' })).toBeVisible()
  await panel.getByRole('button', { name: 'Detach variable from W' }).click()
  await expect(panel.getByRole('textbox', { name: 'W in mm' })).toHaveValue('20')
})

test('a variable created from a stroke weight keeps the weight in pt', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Add stroke' }).click()
  const weight = panel.getByRole('textbox', { name: 'Stroke weight' })
  await weight.fill('3')
  await weight.press('Enter')
  await panel.getByRole('button', { name: 'Apply variable to Stroke weight' }).click()
  await page.getByRole('menu', { name: 'Number variables' }).getByRole('menuitem', { name: 'Create from value' }).click()
  await panel.getByRole('button', { name: 'Detach variable from Stroke weight' }).click()
  await expect(weight).toHaveValue('3')
})

test('a variable is renamed, duplicated and deleted like a swatch', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('tabpanel', { name: 'Assets' })
  const edit = await addVariable(page, 'Number')
  const value = edit.getByRole('textbox', { name: 'Number 1 in Mode 1' })
  await value.fill('7')
  await value.press('Enter')
  await page.keyboard.press('Escape')
  await panel.getByRole('button', { name: /^Number 1/ }).click({ button: 'right' })
  await page.getByRole('menu', { name: 'Variable' }).getByRole('menuitem', { name: 'Rename' }).click()
  await panel.getByRole('textbox', { name: 'Variable name' }).fill('Gap')
  await panel.getByRole('textbox', { name: 'Variable name' }).press('Enter')
  await panel.getByRole('button', { name: /^Gap/ }).click({ button: 'right' })
  await page.getByRole('menu', { name: 'Variable' }).getByRole('menuitem', { name: 'Duplicate' }).click()
  await expect(panel.getByRole('button', { name: 'Gap 1 7' })).toBeVisible()
  await panel.getByRole('button', { name: /^Gap 1/ }).hover()
  await panel.getByRole('button', { name: 'Delete Gap 1' }).click()
  await expect(panel.getByRole('button', { name: /^Gap/ })).toHaveCount(1)
})

test('text with a boolean variable as its condition is shown only in the modes where it is true', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const edit = await addVariable(page, 'Boolean')
  await edit.getByRole('button', { name: 'Add mode' }).click()
  const shown = edit.getByRole('checkbox', { name: 'Boolean 1 in Mode 2' })
  await expect(shown).toBeChecked()
  await shown.uncheck()
  await expect(shown).not.toBeChecked()
  await page.keyboard.press('Escape')
  await expect(edit).toBeHidden()

  await page.getByRole('tab', { name: 'Layers' }).click()
  const layer = page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: /^Satz sets type/ })
  await layer.click()
  const condition = panel.getByRole('combobox', { name: 'Condition' })
  await choose(condition, 'Boolean 1')
  const [[x0, y0], [x1, y1]] = [await screen(page, 15, 95), await screen(page, 133, 125)]
  const ink = async () => (await pixels(page, x0, y0, x1 - x0, y1 - y0)).filter(([r, g, b]) => r + g + b < 384).length
  expect(await ink()).toBeGreaterThan(50)
  await page.keyboard.press('Escape')
  await choose(panel.getByRole('combobox', { name: 'Mode', exact: true }), 'Mode 2')
  await expect.poll(ink).toBe(0)
  await layer.click()
  await expect(condition).toHaveText(/Boolean 1/)
  await choose(condition, 'Always')
  await expect.poll(ink).toBeGreaterThan(50)
})
