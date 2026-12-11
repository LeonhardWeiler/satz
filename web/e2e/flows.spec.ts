import { type Page } from '@playwright/test'
import { expect, test, addMaster, autosaved, current, open, option, overview, choose } from './util'

const start = (page: Page) => page.getByRole('dialog', { name: 'New document' })
const home = (page: Page) => page.getByRole('dialog', { name: 'Projects' })

async function a5Booklet(page: Page) {
  await page.goto('')
  await home(page).getByRole('button', { name: 'New document' }).click()
  const dialog = start(page)
  await dialog.getByRole('radio', { name: /A5/ }).click()
  await dialog.getByRole('textbox', { name: 'Pages' }).fill('8')
  await dialog.getByRole('textbox', { name: 'Pages' }).press('Tab')
  await dialog.getByRole('checkbox', { name: 'Facing pages' }).check()
  await dialog.getByRole('radio', { name: /A5/ }).press('Enter')
  await expect(dialog).toHaveCount(0)
}

test('a first visit creates an a5 booklet, a reload opens it and ctrl+n opens a file', async ({ page }) => {
  page.on('filechooser', () => {})
  await a5Booklet(page)
  const spreads = page.getByRole('navigation', { name: 'Spreads' })
  await expect(spreads.getByRole('button', { name: /^Page / })).toHaveCount(1)
  await expect(current(page, 1)).toBeVisible()
  await page.keyboard.press('PageDown')
  await expect(spreads.getByRole('button', { name: /^Page / })).toHaveText(['2', '3'])

  await autosaved(page, false)
  await page.reload()
  await expect(page.getByLabel('Zoom')).not.toHaveText('0%')
  await expect(start(page)).toHaveCount(0)
  await expect(current(page, 1)).toBeVisible()

  await page.evaluate(() => delete (window as { showOpenFilePicker?: unknown }).showOpenFilePicker)
  await page.keyboard.press('Control+Alt+n')
  const chooser = page.waitForEvent('filechooser')
  await page.keyboard.press('Control+o')
  await (await chooser).setFiles(`${import.meta.dirname}/../../examples/poster.satz`)
  await expect(page).toHaveTitle('poster.satz - Satz')
})

test('the overview lists masters beside vertical spreads, assigns a master and reorders by drag', async ({ page }) => {
  await a5Booklet(page)
  await addMaster(page)
  await page.keyboard.press('Escape')
  await addMaster(page)
  await page.keyboard.press('Escape')
  const region = await overview(page)
  const box = async (name: string) => (await region.getByRole(name === 'Masters' ? 'listbox' : 'group', { name, exact: true }).boundingBox())!
  const masters = await box('Masters')
  const [one, two, four] = [await box('Spread 1'), await box('Spread 2–3'), await box('Spread 4–5')]
  expect(masters.x + masters.width).toBeLessThanOrEqual(one.x)
  expect(one.y).toBeLessThan(two.y)
  expect(two.y).toBeLessThan(four.y)
  expect(two.x).toBe(four.x)
  expect((await option(page, 1).boundingBox())!.x).toBeGreaterThan((await option(page, 2).boundingBox())!.x)

  const master = page.getByRole('complementary', { name: 'Properties' }).getByRole('combobox', { name: 'Master' })
  await option(page, 1).click({ modifiers: ['Control'] })
  await option(page, 3).click({ modifiers: ['Control'] })
  await choose(master, 'A-Master')
  await option(page, 4).click({ modifiers: ['Shift'] })
  await expect(master).toHaveText(/Mixed$/)
  await choose(master, 'B-Master')
  await expect(master).toHaveText(/B-Master$/)

  await region.getByRole('textbox', { name: 'Columns' }).fill('3')
  await region.getByRole('textbox', { name: 'Columns' }).press('Enter')
  await option(page, 6).dragTo(option(page, 2), { targetPosition: { x: 20, y: 2 } })
  for (const [n, b] of [
    [3, false],
    [4, true],
    [5, true],
  ] as const) {
    await overview(page)
    await option(page, n).click()
    await expect(region).toHaveCount(0)
    if (b) await expect(master).toHaveText(/B-Master$/)
    else await expect(master).not.toHaveText(/B-Master$/)
  }
})

test('the top bar keeps every tool and Export inside it at any width', async ({ page }) => {
  await open(page)
  const bar = page.locator('header.bar')
  for (const width of [880, 760, 880, 1000, 1240, 1280, 1400]) {
    await page.setViewportSize({ width, height: 700 })
    if (width === 760) for (const k of ['Alt+1', 'Alt+2']) await page.keyboard.press(k)
    if (width === 760) await expect(page.getByRole('complementary', { name: 'Properties' })).toBeInViewport({ ratio: 1 })
    const whole = await page.evaluate(() => {
      const m = document.querySelector('.bar-mid')!.getBoundingClientRect()
      const s = document.querySelector('.switcher')!.getBoundingClientRect()
      return s.top >= m.bottom || (s.left >= m.left && s.right <= m.right)
    })
    expect(whole).toBe(true)
    const [b, tools, exp] = await Promise.all([bar, page.getByRole('toolbar', { name: 'Tools' }), bar.getByRole('button', { name: 'Export', exact: true })].map((l) => l.boundingBox()))
    expect(tools!.x).toBeGreaterThanOrEqual(b!.x)
    expect(exp!.x + exp!.width).toBeLessThanOrEqual(b!.x + b!.width)
  }
  await expect.poll(() => page.getByRole('toolbar', { name: 'Tools' }).evaluate((t) => t.scrollWidth - t.clientWidth)).toBe(0)
})

test('the zoom in the top bar opens the zoom menu', async ({ page }) => {
  await open(page)
  await page.keyboard.press('Escape')
  const zoom = page.getByRole('button', { name: 'Zoom' })
  await zoom.click()
  await expect(page.getByRole('menuitem', { name: /^Zoom to selection/ })).toBeDisabled()
  await page.getByRole('menuitem', { name: /^Zoom to 100%/ }).click()
  await expect(zoom).toHaveText('100%')
  for (let i = 0; i < 24; i++) await page.keyboard.press('Control+=')
  await expect(zoom).toHaveText('6400%')
})

test('f6 and shift f6 cycle the focus through the bar, the panels and the canvas', async ({ page }) => {
  await open(page)
  await page.keyboard.press('Escape')
  const inside = (s: string) => page.evaluate((s) => !!document.activeElement?.closest(s), s)
  for (const s of ['.bar', '.left [role=tab][aria-selected=true], .left [role=tree]', '.canvas', '.right', '.bar']) {
    await page.keyboard.press('F6')
    expect(await inside(s)).toBe(true)
  }
  await page.keyboard.press('Shift+F6')
  expect(await inside('.right')).toBe(true)
  const ring = await page.evaluate(() => getComputedStyle(document.activeElement!).outlineWidth)
  expect(ring).toBe('2px')
  await page.keyboard.press('Alt+2')
  await page.keyboard.press('F6')
  await page.keyboard.press('Shift+F6')
  expect(await inside('.canvas')).toBe(true)
  await page.keyboard.press('.')
  await expect(page.getByRole('region', { name: 'Page overview' })).toBeVisible()
  for (const s of ['.bar', '.left', '.overview', '.bar']) {
    await page.keyboard.press('F6')
    expect(await inside(s)).toBe(true)
  }
})

test('a narrow window hides the panels and keeps the choice of a wide one', async ({ page }) => {
  await open(page)
  const props = page.getByRole('complementary', { name: 'Properties' })
  await page.keyboard.press('Alt+2')
  await expect(props).not.toBeInViewport()
  await page.setViewportSize({ width: 900, height: 700 })
  await expect(page.getByRole('tree', { name: 'Layers' })).not.toBeInViewport()
  await page.keyboard.press('Alt+2')
  await expect(props).toBeInViewport()
  await page.setViewportSize({ width: 1448, height: 1160 })
  await expect(props).not.toBeInViewport()
  await expect(page.getByRole('tree', { name: 'Layers' })).toBeInViewport()
})

test('shift w hides the interface with a notice that goes when it shows again', async ({ page }) => {
  await open(page)
  await page.keyboard.press('Escape')
  const status = page.locator('.status')
  await page.keyboard.press('Shift+W')
  await expect(status).toContainText('shows the interface again')
  await page.keyboard.press('Shift+W')
  await expect(status).toBeEmpty()
})
