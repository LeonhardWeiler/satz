import { readFileSync } from 'node:fs'
import { type Locator, type Page } from '@playwright/test'
import { expect, test, assets, colors, near, open, screen, choose } from './util'

async function expectInside(page: Page, el: Locator) {
  const box = (await el.boundingBox())!
  const { width, height } = page.viewportSize()!
  expect(box.x).toBeGreaterThanOrEqual(0)
  expect(box.y).toBeGreaterThanOrEqual(0)
  expect(box.x + box.width).toBeLessThanOrEqual(width)
  expect(box.y + box.height).toBeLessThanOrEqual(height)
}

test('the color picker and the shape menu stay inside the window', async ({ page }) => {
  await open(page)
  await page.setViewportSize({ width: 1400, height: 640 })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Sun' }).click()
  await page.getByRole('button', { name: 'Shadow color' }).click()
  const picker = page.getByRole('dialog', { name: 'Shadow color' })
  await expect(picker).toBeVisible()
  await expectInside(page, picker)
  await page.keyboard.press('Escape')
  await expect(picker).toBeHidden()
  await expect(page.getByRole('button', { name: 'Shadow color' })).toBeFocused()

  await page.setViewportSize({ width: 1000, height: 200 })
  await page.getByRole('button', { name: 'Shape tools' }).click()
  await expectInside(page, page.getByRole('menu', { name: 'Shape tools' }))
})

test('the color picker follows its button when the properties panel scrolls', async ({ page }) => {
  await open(page)
  await page.setViewportSize({ width: 1400, height: 480 })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  const panel = page.getByRole('complementary', { name: 'Properties' })
  for (let i = 0; i < 12; i++) await panel.getByRole('button', { name: 'Add effect' }).click()
  const button = panel.getByRole('button', { name: 'Fill color' })
  const y = async () => (await button.boundingBox())!.y
  await panel.evaluate((el, d) => el.scrollBy(0, d), (await y()) - 200)
  await button.click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  await panel.evaluate((el) => el.scrollBy(0, 180))
  expect(await y()).toBeCloseTo(20)
  await expect.poll(async () => (await picker.boundingBox())!.y).toBeCloseTo(20)
})

test('hex, saturation, hue and alpha change the fill', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  const [x, y] = await screen(page, 74, 7)
  const color = async () => (await colors(page, [[x, y]]))[0]

  await picker.getByRole('textbox', { name: 'Hex' }).fill('00ff00')
  await picker.getByRole('textbox', { name: 'Hex' }).press('Enter')
  expect(near(await color(), [0, 255, 0])).toBe(true)

  const area = (await picker.getByRole('slider', { name: 'Saturation and brightness' }).boundingBox())!
  await page.mouse.click(area.x + 1, area.y + area.height - 1)
  expect(near(await color(), [0, 0, 0])).toBe(true)
  await page.mouse.click(area.x + area.width - 1, area.y + 1)
  expect(near(await color(), [0, 255, 0])).toBe(true)

  await picker.getByRole('textbox', { name: 'Hex' }).fill('0f0')
  await picker.getByRole('textbox', { name: 'Hex' }).press('Enter')
  const hue = picker.getByRole('slider', { name: 'Hue' })
  await hue.focus()
  await hue.press('Home')
  expect(near(await color(), [255, 0, 0])).toBe(true)
  await expect(picker.getByRole('textbox', { name: 'Hex' })).toHaveValue('#FF0000')

  await picker.getByRole('slider', { name: 'Opacity' }).fill('40')
  const value = panel.getByRole('textbox', { name: 'Fill value' })
  await expect(value).toHaveValue('#FF0000')
  await expect(panel.getByRole('textbox', { name: 'Fill opacity in %' })).toHaveValue('40')

  await page.mouse.click(10, 10)
  await expect(picker).toBeHidden()
  await page.keyboard.press('Control+z')
  await expect(value).toHaveValue(/^#[0-9A-F]{6}$/)
  await value.fill('0f0')
  await value.press('Enter')
  await expect(value).toHaveValue('#00FF00')
  await value.fill('green')
  await value.press('Enter')
  await expect(value).toHaveValue('#00FF00')
})

test('the hex field changes a colour only when another hex is entered', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await choose(panel.getByRole('combobox', { name: 'Color mode' }), 'CMYK')
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  const value = panel.getByRole('textbox', { name: 'Fill value' })
  await value.fill('0 0 0 100')
  await value.press('Enter')
  await panel.getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  const hex = picker.getByRole('textbox', { name: 'Hex' })
  const shown = await hex.inputValue()
  await hex.press('Enter')
  await hex.press('Tab')
  await expect(value).toHaveValue('0 0 0 100')
  await hex.fill('nonsense')
  await hex.press('Tab')
  await expect(hex).toHaveValue(shown)
  await hex.fill('ff0000')
  await hex.press('Escape')
  await expect(picker).toBeHidden()
  await expect(value).toHaveValue('0 0 0 100')
})

test('the picker copies cmyk as text and takes it pasted in common notations', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await choose(panel.getByRole('combobox', { name: 'Color mode' }), 'CMYK')
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  const field = (name: string) => picker.getByRole('textbox', { name })
  for (const text of ['20 / 40 / 0 / 10', 'C20 M40 Y0 K10']) {
    await page.evaluate((t) => navigator.clipboard.writeText(t), text)
    await field('Black').focus()
    await page.keyboard.press('Control+v')
    for (const [name, v] of [
      ['Cyan', '20'],
      ['Magenta', '40'],
      ['Yellow', '0'],
      ['Black', '10'],
    ] as const)
      await expect(field(name)).toHaveValue(v)
    await field('Cyan').fill('0')
    await field('Cyan').press('Enter')
  }
  await picker.focus()
  await page.keyboard.press('Control+c')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('0 40 0 10')

  await page.keyboard.press('Escape')
  const value = panel.getByRole('textbox', { name: 'Fill value' })
  await value.fill('C100 M100 Y100 K100')
  await value.press('Enter')
  await expect(value).toHaveValue('100 100 100 100')
  expect(await value.evaluate((e) => e.scrollWidth <= e.clientWidth)).toBe(true)
})

test('a cmyk document shows and takes cmyk values in the picker', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const rects = page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true })
  await choose(panel.getByRole('combobox', { name: 'Color mode' }), 'CMYK')

  await rects.last().click()
  await panel.getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  await expect(picker.getByRole('textbox', { name: 'Hex' })).toBeVisible()
  const field = (name: string) => picker.getByRole('textbox', { name })
  for (const [name, v] of [
    ['Cyan', '100'],
    ['Magenta', '0'],
    ['Yellow', '0'],
    ['Black', '0'],
  ] as const) {
    await field(name).fill(v)
    await field(name).press('Enter')
  }
  const [x, y] = await screen(page, 74, 7)
  expect(near((await colors(page, [[x, y]]))[0], [0, 163, 228])).toBe(true)

  const hue = picker.getByRole('slider', { name: 'Hue' })
  await hue.focus()
  await hue.press('Home')
  expect(Number(await field('Cyan').inputValue())).toBeLessThan(5)
  expect(Number(await field('Magenta').inputValue())).toBeGreaterThan(80)
  await picker.getByRole('slider', { name: 'Black' }).fill('50')
  await expect(field('Black')).toHaveValue('50')

  await page.keyboard.press('Escape')
  await expect(picker).toBeHidden()
  await page.keyboard.press('Escape')
  await page.keyboard.press('r')
  const [ax, ay] = await screen(page, 20, 90)
  await page.mouse.move(ax, ay)
  await page.mouse.down()
  await page.mouse.move(ax + 60, ay + 40, { steps: 3 })
  await page.mouse.up()
  await panel.getByRole('button', { name: 'Fill color' }).click()
  await expect(field('Black')).toHaveValue('15')
})

test('a spot swatch is made in the swatches panel, bound in the picker, tinted and deleted', async ({ page }) => {
  await open(page)
  await assets(page)
  const swatches = page.getByRole('region', { name: 'Swatches' })
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await swatches.getByRole('button', { name: 'Add swatch' }).click()
  const editor = page.getByRole('dialog', { name: 'Edit swatch' })
  await editor.getByRole('textbox', { name: 'Name' }).fill('HKS 43')
  await editor.getByRole('checkbox', { name: 'Spot color' }).check()
  for (const [name, v] of [
    ['Cyan', '100'],
    ['Magenta', '60'],
    ['Yellow', '0'],
    ['Black', '0'],
  ] as const) {
    await editor.getByRole('textbox', { name }).fill(v)
    await editor.getByRole('textbox', { name }).press('Enter')
  }
  await page.keyboard.press('Escape')
  await expect(editor).toBeHidden()
  await expect(swatches.getByRole('option', { name: 'HKS 43' })).toHaveAttribute('title', /Spot color/)

  await page.getByRole('tab', { name: 'Layers' }).click()
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Sun' }).click()
  await panel.getByRole('button', { name: 'Shadow color' }).click()
  const shadow = page.getByRole('dialog', { name: 'Shadow color' })
  await shadow.getByRole('tab', { name: 'Swatches' }).click()
  await expect(shadow.getByRole('option', { name: 'HKS 43' })).toBeVisible()
  await expect(shadow.getByRole('button', { name: 'Add to swatches' })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  await picker.getByRole('tab', { name: 'Swatches' }).click()
  await picker.getByRole('option', { name: 'HKS 43' }).click()
  await expect(picker).toBeHidden()
  const [x, y] = await screen(page, 74, 7)
  const [r, , b] = (await colors(page, [[x, y]]))[0]
  expect(b - r).toBeGreaterThan(100)
  await expect(panel.getByText('HKS 43')).toBeVisible()
  await panel.getByRole('textbox', { name: 'Fill tint' }).fill('0')
  await panel.getByRole('textbox', { name: 'Fill tint' }).press('Enter')
  expect(near((await colors(page, [[x, y]]))[0], [255, 255, 255])).toBe(true)
  await panel.getByRole('textbox', { name: 'Fill tint' }).fill('100')
  await panel.getByRole('textbox', { name: 'Fill tint' }).press('Enter')
  expect(await panel.getByRole('textbox', { name: 'Fill tint' }).evaluate((e) => [e, e.closest('.field')!].every((e) => e.scrollWidth <= e.clientWidth))).toBe(true)

  await assets(page)
  await swatches.getByRole('option', { name: 'HKS 43' }).hover()
  await swatches.getByRole('button', { name: 'Delete HKS 43' }).click()
  await expect(swatches.getByRole('option')).toHaveCount(0)
  await expect(panel.getByRole('textbox', { name: 'Fill value' })).toBeVisible()
  const [r2, , b2] = (await colors(page, [[x, y]]))[0]
  expect(b2 - r2).toBeGreaterThan(100)
})

test('a click on a swatch edits it, also with a selection', async ({ page }) => {
  await open(page)
  await assets(page)
  const swatches = page.getByRole('region', { name: 'Swatches' })
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const editor = page.getByRole('dialog', { name: 'Edit swatch' })
  await swatches.getByRole('button', { name: 'Add swatch' }).click()
  await editor.getByRole('textbox', { name: 'Name' }).fill('Ink')
  await editor.getByRole('textbox', { name: 'Name' }).press('Enter')
  await page.keyboard.press('Escape')
  await expect(editor).toBeHidden()

  await page.getByRole('tab', { name: 'Layers' }).click()
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).first().click()
  await assets(page)
  await swatches.getByRole('option', { name: 'Ink' }).click()
  await expect(editor).toBeVisible()
  await expect(panel.getByText('Ink')).toHaveCount(0)
})

test('arrow keys in the saturation area do not move the layer', async ({ page }) => {
  await open(page)
  await page.getByRole('tab', { name: 'Layers' }).click()
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  const x = page.getByRole('region', { name: 'Layout' }).getByTitle('X in mm').getByRole('textbox')
  const before = await x.inputValue()
  await page.getByRole('complementary', { name: 'Properties' }).getByRole('button', { name: 'Fill color' }).click()
  const area = page.getByRole('dialog', { name: 'Fill color' }).getByRole('slider', { name: 'Saturation and brightness' })
  await area.focus()
  await area.press('ArrowRight')
  await expect(x).toHaveValue(before)
})

test('a new swatch never repeats the name of an existing one and an rgb document gives rgb swatches no warning', async ({ page }) => {
  await open(page)
  await assets(page)
  const swatches = page.getByRole('region', { name: 'Swatches' })
  const add = async () => {
    await swatches.getByRole('button', { name: 'Add swatch' }).click()
    await page.keyboard.press('Escape')
  }
  await add()
  await add()
  await swatches.getByRole('option', { name: 'Swatch 1' }).hover()
  await swatches.getByRole('button', { name: 'Delete Swatch 1' }).click()
  await add()
  await expect(swatches.getByRole('option')).toHaveText(['Swatch 2', 'Swatch 3'])
  await expect(swatches.locator('.swatch-warn')).toHaveCount(0)

  const menu = page.getByRole('menu', { name: 'Swatch' })
  await swatches.getByRole('option', { name: 'Swatch 2' }).click({ button: 'right' })
  await menu.getByRole('menuitem', { name: 'Duplicate' }).click()
  await expect(swatches.getByRole('option')).toHaveText(['Swatch 2', 'Swatch 3', 'Swatch 4'])
  await swatches.getByRole('option', { name: 'Swatch 4' }).click({ button: 'right' })
  await menu.getByRole('menuitem', { name: 'Rename' }).click()
  await swatches.getByRole('textbox', { name: 'Swatch name' }).fill('Ink')
  await page.keyboard.press('Enter')
  await swatches.getByRole('option', { name: 'Swatch 3' }).click({ button: 'right' })
  await menu.getByRole('menuitem', { name: 'Delete' }).click()
  await expect(swatches.getByRole('option')).toHaveText(['Swatch 2', 'Ink'])
})

test('a spot color made from black gets k 100 as its alternate', async ({ page }) => {
  await open(page)
  await assets(page)
  await page.getByRole('button', { name: 'Add swatch' }).click()
  const editor = page.getByRole('dialog', { name: 'Edit swatch' })
  await editor.getByRole('checkbox', { name: 'Spot color' }).check()
  for (const [name, v] of [
    ['Cyan', '0'],
    ['Magenta', '0'],
    ['Yellow', '0'],
    ['Black', '100'],
  ] as const)
    await expect(editor.getByRole('textbox', { name })).toHaveValue(v)
})

test('a double click on a swatch renames it in place and escape keeps the name', async ({ page }) => {
  await open(page)
  await assets(page)
  const swatches = page.getByRole('region', { name: 'Swatches' })
  await swatches.getByRole('button', { name: 'Add swatch' }).click()
  await page.keyboard.press('Escape')
  await swatches.getByRole('option', { name: /Swatch 1/ }).dblclick()
  const name = swatches.getByRole('textbox', { name: 'Swatch name' })
  await name.fill('Paper')
  await name.press('Enter')
  await expect(swatches.getByRole('option', { name: /Paper/ })).toBeVisible()
  await swatches.getByRole('option', { name: /Paper/ }).dblclick()
  await name.fill('Ink')
  await name.press('Escape')
  await expect(swatches.getByRole('option', { name: /Paper/ })).toBeVisible()
})

test('a cmyk document takes an uploaded icc profile and goes back to fogra51', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await choose(panel.getByRole('combobox', { name: 'Color mode' }), 'CMYK')
  const profile = panel.getByRole('combobox', { name: 'Profile' })
  await expect(profile).toHaveText(/FOGRA51$/)
  const upload = async (name: string, buffer: Buffer) => {
    const chooser = page.waitForEvent('filechooser')
    await choose(profile, 'Upload ICC…')
    await (await chooser).setFiles({ name, mimeType: 'application/vnd.iccprofile', buffer })
  }
  await upload('notes.icc', Buffer.from('notes'))
  await expect(page.getByText('Could not use notes.icc: not an ICC profile.')).toBeVisible()
  const icc = readFileSync(new URL('../../engine/icc/FOGRA51.icc', import.meta.url))
  icc.writeUInt8(icc.readUInt8(24) ^ 1, 24)
  await upload('own.icc', icc)
  await expect(profile).toHaveText(/FOGRA51 \(Satz\)$/)
  await choose(profile, 'FOGRA51')
  await expect(profile).toHaveText(/FOGRA51$/)
})

test('add to swatches in the picker adds the color as a swatch and binds it', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  const options = picker.getByRole('option')
  await picker.getByRole('tab', { name: 'Swatches' }).click()
  const before = await options.count()
  await picker.getByRole('tab', { name: 'Custom' }).click()
  await picker.getByRole('button', { name: 'Add to swatches' }).click()
  await expect(options).toHaveCount(before + 1)
  await expect(options.last()).toHaveAttribute('aria-selected', 'true')
})

test('an effect row shows its colour and type, its offset and blur open in a popover', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Add effect' }).press('Enter')
  const effects = panel.getByRole('region', { name: 'Effects' })
  await expect(effects.getByRole('button', { name: 'Shadow color' })).toBeVisible()
  await expect(effects.getByRole('textbox')).toHaveCount(0)
  await effects.getByRole('button', { name: 'Effect settings' }).click()
  const settings = page.getByRole('dialog', { name: 'Effect settings' })
  await settings.getByRole('textbox', { name: 'Shadow offset Y in mm' }).fill('3')
  await settings.getByRole('textbox', { name: 'Shadow offset Y in mm' }).press('Enter')
  await page.keyboard.press('Escape')
  await expect(settings).toHaveCount(0)
  await effects.getByRole('button', { name: 'Effect settings' }).click()
  await expect(settings.getByRole('textbox', { name: 'Shadow offset Y in mm' })).toHaveValue('3')
})

test('the harmony wheel picks a colour of a harmony and adds the harmony to the swatches', async ({ page }) => {
  await open(page)
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await page.getByRole('complementary', { name: 'Properties' }).getByRole('button', { name: 'Fill color' }).click()
  const picker = page.getByRole('dialog', { name: 'Fill color' })
  await picker.getByRole('textbox', { name: 'Hex' }).fill('ff0000')
  await picker.getByRole('textbox', { name: 'Hex' }).press('Enter')
  await picker.getByRole('tab', { name: 'Harmony' }).click()
  await choose(picker.getByRole('combobox', { name: 'Harmony' }), 'Triadic')
  const colors = picker.getByRole('group', { name: 'Harmony colors' }).getByRole('button')
  await expect(colors).toHaveCount(3)
  expect(await colors.evaluateAll((b) => b.map((e) => e.getAttribute('title')))).toEqual(['#FF0000', '#00FF00', '#0000FF'])
  const wheel = picker.getByRole('slider', { name: 'Hue and saturation' })
  await wheel.focus()
  await page.keyboard.press('Shift+ArrowRight')
  await expect(wheel).toHaveAttribute('aria-valuenow', '10')
  await page.keyboard.press('Shift+ArrowLeft')
  await colors.nth(1).click()
  await picker.getByRole('tab', { name: 'Custom' }).click()
  await expect(picker.getByRole('textbox', { name: 'Hex' })).toHaveValue('#00FF00')
  await picker.getByRole('tab', { name: 'Custom' }).press('ArrowRight')
  await expect(picker.getByRole('tab', { name: 'Harmony', selected: true })).toBeFocused()
  await picker.getByRole('button', { name: 'Add harmony to swatches' }).click()
  await expect(picker.getByRole('listbox', { name: 'Swatches' }).getByRole('option')).toHaveCount(3)
})
