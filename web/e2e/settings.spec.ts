import { expect, test } from '@playwright/test'
import { autosaved, choose, open } from './util'

test('the length unit is set in the settings and survives a reload', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).first().click()
  const x = Number(await panel.getByRole('textbox', { name: 'X in mm' }).inputValue())

  await page.keyboard.press('Control+Comma')
  const dialog = page.getByRole('dialog', { name: 'Settings' })
  await choose(dialog.getByRole('combobox', { name: 'Unit' }), 'Inches')
  await page.keyboard.press('Escape')

  await expect(panel.getByRole('textbox', { name: 'X in in' })).toHaveValue(String(Math.round((x / 25.4) * 100) / 100))
  await autosaved(page, false)
  await page.reload()
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).first().click()
  await expect(panel.getByRole('textbox', { name: 'X in in' })).toBeVisible()
})

test('the theme follows the system until light or dark is chosen', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' })
  await open(page)
  const root = page.locator('html')
  await expect(root).toHaveAttribute('data-theme', 'dark')
  await page.emulateMedia({ colorScheme: 'light' })
  await expect(root).toHaveAttribute('data-theme', 'light')
  await expect(page.locator('meta[name=theme-color]')).toHaveAttribute('content', 'rgb(250, 250, 250)')

  await page.keyboard.press('Control+Comma')
  await choose(page.getByRole('dialog', { name: 'Settings' }).getByRole('combobox', { name: 'Theme' }), 'Dark')
  await expect(root).toHaveAttribute('data-theme', 'dark')
  await page.reload()
  await expect(root).toHaveAttribute('data-theme', 'dark')
})

test('the loading screen and the browser bar follow the chosen theme', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('satz.settings', JSON.stringify({ theme: 'light' })))
  await page.route(/\.js$/, (route) => route.abort())
  await page.goto('/')
  await expect(page.getByRole('progressbar', { name: 'Loading Satz' })).toBeVisible()
  await expect(page.locator('body')).toHaveCSS('background-color', 'rgb(250, 250, 250)')
  await expect(page.locator('meta[name=theme-color]')).toHaveAttribute('content', 'rgb(250, 250, 250)')
})

test('a shortcut changed in the shortcut list runs its command and frees the old keys', async ({ page }) => {
  await open(page)
  await page.keyboard.press('?')
  const help = page.getByRole('dialog', { name: 'Settings' })
  const keys = help.getByRole('button', { name: 'Shortcut for Rectangle tool' })
  await keys.click()
  await page.keyboard.press('q')
  await expect(keys).toHaveText('Q')
  await page.keyboard.press('Escape')

  const tool = page.getByRole('toolbar', { name: 'Tools' })
  await page.keyboard.press('q')
  await expect(tool.getByRole('button', { name: 'Rectangle', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await tool.getByRole('button', { name: 'Rectangle', exact: true }).hover()
  await expect(page.getByRole('tooltip')).toHaveText('RectangleQ')
  await page.keyboard.press('v')
  await page.keyboard.press('r')
  await expect(tool.getByRole('button', { name: 'Move', exact: true })).toHaveAttribute('aria-pressed', 'true')

  await page.keyboard.press('?')
  await keys.click()
  await page.keyboard.press('Backspace')
  await expect(keys).toHaveText('R')
})

test('a shortcut that another command has swaps the keys of both and says so', async ({ page }) => {
  await open(page)
  await page.keyboard.press('?')
  const help = page.getByRole('dialog', { name: 'Settings' })
  await help.getByRole('button', { name: 'Shortcut for Rectangle tool' }).click()
  await page.keyboard.press('v')
  await expect(help.getByRole('status')).toHaveText('Move tool takes R')
  await expect(help.getByRole('button', { name: 'Shortcut for Move tool' })).toHaveText('R')
  await page.keyboard.press('Escape')

  const tool = page.getByRole('toolbar', { name: 'Tools' })
  await page.keyboard.press('v')
  await expect(tool.getByRole('button', { name: 'Rectangle', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('r')
  await expect(tool.getByRole('button', { name: 'Move', exact: true })).toHaveAttribute('aria-pressed', 'true')
})

test('keys that Satz, the browser or the clipboard need are refused and the next ones are taken', async ({ page }) => {
  await open(page)
  await page.keyboard.press('?')
  const help = page.getByRole('dialog', { name: 'Settings' })
  const keys = help.getByRole('button', { name: 'Shortcut for Rectangle tool' })
  const note = help.getByRole('status')
  await keys.click()
  for (const [combo, keeper] of [
    ['ArrowUp', 'Satz'],
    ['Tab', 'Satz'],
    ['Shift+Enter', 'Satz'],
    ['Space', 'Satz'],
    ['F5', 'the browser'],
    ['Control+w', 'the browser'],
    ['Control+c', 'Copy'],
  ] as const) {
    await page.keyboard.press(combo)
    await expect(note).toHaveText(`Those keys stay with ${keeper}. Press others.`)
    await expect(note).toBeInViewport()
    await expect(keys).toContainText('Press a key')
  }
  await page.keyboard.press('Control+a')
  await expect(note).toHaveText('Select all takes R')
  await expect(keys).toHaveText('Ctrl+A')
  await expect(help.getByRole('button', { name: 'Shortcut for Copy' })).toHaveCount(0)
})

test('the layers of the spread are listed under a heading for each page', async ({ page }) => {
  await open(page)
  await page.getByRole('button', { name: 'Add page' }).click()
  await page.getByRole('button', { name: 'Add page' }).click()
  const tree = page.getByRole('tree', { name: 'Layers' })
  await expect(tree.getByRole('button', { name: 'Page 2' })).toHaveCount(0)

  await page.keyboard.press('Control+Comma')
  await choose(page.getByRole('dialog', { name: 'Settings' }).getByRole('combobox', { name: 'Layers panel shows' }), 'Current spread')
  await page.keyboard.press('Escape')
  await expect(tree.getByRole('button', { name: /^Page \d$/ })).toHaveText(['Page 2', 'Page 3'])
  for (const n of ['Page 2', 'Page 3']) await expect(page.getByRole('navigation', { name: 'Spreads' }).getByRole('button', { name: n })).toHaveAttribute('aria-pressed', 'true')
  await tree.getByRole('button', { name: 'Page 2' }).click()
  await expect(tree.getByRole('treeitem', { name: 'Page 2' })).toHaveAttribute('aria-expanded', 'false')
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await panel.getByRole('button', { name: 'Page options' }).click()
  await panel.getByRole('checkbox', { name: 'Start section' }).check()
  await choose(panel.getByRole('combobox', { name: 'Numbering' }), 'i, ii, iii')
  await expect(tree.getByRole('button', { name: /^Page \w+$/ })).toHaveText(['Page 2', 'Page iii'])
})

test('zoom to 100% shows the page at the size measured against a reference in the settings', async ({ page }) => {
  await open(page)
  await page.keyboard.press('Control+Comma')
  const dialog = page.getByRole('dialog', { name: 'Settings' })
  await dialog.getByRole('button', { name: 'Screen size' }).click()
  await dialog.getByRole('slider', { name: 'Screen size' }).fill('3')
  expect((await dialog.locator('.measure').boundingBox())!.width).toBeCloseTo(256.8, 0)
  await choose(dialog.getByRole('combobox', { name: 'Reference' }), 'A4 width')
  expect((await dialog.locator('.measure').boundingBox())!.width).toBeCloseTo(630, 0)
  await page.keyboard.press('Escape')
  await page.keyboard.press('Control+0')
  await expect(page.getByRole('button', { name: 'Zoom' })).toHaveText('100%')
})

test('a setting changed in one tab reaches the other and survives its next change', async ({ page, context }) => {
  await open(page)
  const other = await context.newPage()
  await open(other)
  await page.keyboard.press('Control+Comma')
  await choose(page.getByRole('dialog', { name: 'Settings' }).getByRole('combobox', { name: 'Theme' }), 'Light')
  await expect(other.locator('html')).toHaveAttribute('data-theme', 'light')

  await other.keyboard.press('Control+Comma')
  await choose(other.getByRole('dialog', { name: 'Settings' }).getByRole('combobox', { name: 'Unit' }), 'Inches')
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('a tooltip shows on keyboard focus and hides on Escape, and a hovered button keeps its name', async ({ page }) => {
  await open(page)
  const tool = page.getByRole('toolbar', { name: 'Tools' })
  const rect = tool.getByRole('button', { name: 'Rectangle', exact: true })
  await rect.hover()
  await expect(page.getByRole('tooltip')).toHaveText('RectangleR')
  await expect(rect).toHaveAccessibleName('Rectangle')

  await tool.getByRole('button', { name: 'Move', exact: true }).focus()
  await page.keyboard.press('Tab')
  await expect(tool.getByRole('button', { name: 'Frame', exact: true })).toBeFocused()
  await expect(page.getByRole('tooltip')).toHaveText('FrameF')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('tooltip')).toHaveCount(0)
})
