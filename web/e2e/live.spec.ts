import type { Browser, Page, WebSocketRoute } from '@playwright/test'
import { assets, autosaved, choose, drag, expect, open, screen, test } from './util'

const layers = (page: Page) => page.getByRole('tree', { name: 'Layers' }).getByRole('treeitem')
const fonts = (page: Page) => page.getByRole('region', { name: 'Fonts' })

async function share(page: Page, what = 'Can edit') {
  await page.getByRole('button', { name: 'Share' }).click()
  const dialog = page.getByRole('dialog', { name: 'Share' })
  await dialog.getByRole('button', { name: 'Create links' }).click()
  await expect(dialog.getByRole('status')).toHaveText('Live')
  const link = await dialog.getByRole('textbox', { name: what }).inputValue()
  await page.keyboard.press('Escape')
  return link
}

async function visit(browser: Browser, link: string) {
  const page = await (await browser.newContext()).newPage()
  await page.setViewportSize({ width: 1448, height: 1160 })
  await page.goto(link)
  await expect(page.getByRole('button', { name: 'Share, Live' })).toBeVisible()
  return page
}

async function rect(page: Page, x: number) {
  await page.keyboard.press('r')
  await drag(page, await screen(page, x, 150), await screen(page, x + 15, 165))
}

test('a shared project is edited by both sides and each undoes its own edits', async ({ page, browser }) => {
  await open(page)
  const other = await visit(browser, await share(page))
  const n = await layers(page).count()
  await autosaved(other, false)
  await other.reload()
  await expect(layers(other)).toHaveCount(n)
  await rect(page, 20)
  await expect(layers(other)).toHaveCount(n + 1)
  await rect(other, 60)
  await expect(layers(page)).toHaveCount(n + 2)
  await page.keyboard.press('Control+z')
  await expect(layers(other)).toHaveCount(n + 1)
  await expect(layers(page)).toHaveCount(n + 1)
  await other.keyboard.press('Control+z')
  await expect(layers(page)).toHaveCount(n)
})

test('opening the link of the open project again leaves one connection', async ({ page }) => {
  await open(page)
  let connections = 0
  page.on('websocket', (s) => {
    connections++
    s.on('close', () => connections--)
  })
  const link = await share(page)
  await autosaved(page, false)
  const again = page.waitForEvent('websocket')
  await page.evaluate((link) => (location.hash = new URL(link).hash), link)
  await again
  await expect(page.getByRole('button', { name: 'Share, Live' })).toBeVisible()
  await expect.poll(() => connections).toBe(1)
})

test('edits made offline arrive with the next connection, also after a reload', { annotation: { type: 'errors' } }, async ({ page, browser }) => {
  let online = true
  const sockets: WebSocketRoute[] = []
  await page.routeWebSocket(/\/live\//, (ws) => {
    if (!online) return void ws.close()
    sockets.push(ws)
    ws.connectToServer()
  })
  await open(page)
  const other = await visit(browser, await share(page))
  const n = await layers(page).count()
  const live = page.getByRole('button', { name: 'Share, Live' })
  for (const reload of [false, true]) {
    const before = await layers(page).count()
    online = false
    for (const ws of sockets.splice(0)) await ws.close()
    await expect(page.getByRole('button', { name: 'Share, Offline' })).toBeVisible()
    await rect(page, 20)
    await rect(other, 60)
    await expect(layers(page)).toHaveCount(before + 1)
    if (reload) {
      await autosaved(page)
      await page.reload()
      await expect(page.getByRole('button', { name: 'Share, Offline' })).toBeVisible()
    }
    online = true
    await page.evaluate(() => dispatchEvent(new Event('online')))
    await expect(live).toBeVisible()
    await expect(layers(page)).toHaveCount(before + 2)
    await expect(layers(other)).toHaveCount(before + 2)
  }
  await expect(layers(other)).toHaveCount(n + 4)
})

test('a project that is no longer shared stays with everyone, the link ends', { annotation: { type: 'errors' } }, async ({ page, browser }) => {
  await open(page)
  const link = await share(page)
  const other = await visit(browser, link)
  const n = await layers(page).count()
  await page.getByRole('button', { name: 'Share, Live' }).click()
  await page.getByRole('button', { name: 'Stop sharing' }).click()
  await page.getByRole('button', { name: 'Stop sharing' }).last().click()
  await expect(other.getByRole('status')).toHaveText(/no longer shared/)
  await expect(layers(other)).toHaveCount(n)
  const late = await (await browser.newContext()).newPage()
  await late.goto(link)
  await expect(late.getByRole('status')).toHaveText(/it is no longer shared/)
})

test('the link to view shows the project live and changes nothing until it is copied', async ({ page, browser }) => {
  await open(page)
  await rect(page, 20)
  const viewer = await visit(browser, await share(page, 'Can view'))
  const n = await layers(page).count()
  await expect(layers(viewer)).toHaveCount(n)
  await expect(viewer.getByRole('toolbar', { name: 'Tools' })).toBeHidden()
  await rect(viewer, 60)
  const [x, y] = await screen(viewer, 27, 157)
  await viewer.mouse.click(x, y)
  await expect(viewer.getByRole('treeitem', { selected: true })).toHaveCount(1)
  await expect(viewer.getByRole('complementary', { name: 'Properties' }).getByRole('textbox').first()).toBeDisabled()
  await drag(viewer, [x, y], [x + 50, y + 50])
  await viewer.keyboard.press('Delete')
  await viewer.keyboard.press('Control+d')
  await rect(page, 100)
  await expect(layers(viewer)).toHaveCount(n + 1)
  await expect(layers(page)).toHaveCount(n + 1)

  await viewer.reload()
  await expect(viewer.getByText('View only')).toBeVisible()
  await viewer.getByRole('button', { name: 'Make a copy' }).click()
  await expect(viewer.getByRole('heading', { name: 'copy' })).toBeVisible()
  await rect(viewer, 60)
  await expect(layers(viewer)).toHaveCount(n + 2)
  await expect(layers(page)).toHaveCount(n + 1)
})

test('the link to edit turns a viewed project into an edited one', async ({ page, browser }) => {
  await open(page)
  const viewer = await visit(browser, await share(page, 'Can view'))
  await page.getByRole('button', { name: 'Share, Live' }).click()
  const edit = await page.getByRole('textbox', { name: 'Can edit' }).inputValue()
  await page.keyboard.press('Escape')
  await autosaved(viewer, false)
  await viewer.evaluate((link) => (location.hash = new URL(link).hash), edit)
  await expect(viewer.getByRole('toolbar', { name: 'Tools' })).toBeVisible()
  const n = await layers(page).count()
  await rect(viewer, 60)
  await expect(layers(page)).toHaveCount(n + 1)
})

test('a font added by one side sets the text of the other and stays in the project', async ({ page, browser }) => {
  await open(page)
  await assets(page)
  const chooser = page.waitForEvent('filechooser')
  await fonts(page).getByRole('button', { name: 'Add font' }).click()
  await page.getByRole('menuitem', { name: 'Font files…' }).click()
  await (await chooser).setFiles(new URL('../../engine/fonts/DMMono-Regular.ttf', import.meta.url).pathname)
  await expect(fonts(page)).toContainText('DM Mono Regular')
  const other = await visit(browser, await share(page))
  await page.getByRole('tab', { name: 'Layers' }).click()
  await layers(page)
    .getByRole('button', { name: /^Satz sets type/ })
    .click()
  await choose(page.getByRole('combobox', { name: 'Font', exact: true }), 'DM Mono')
  await assets(other)
  await expect(fonts(other).getByRole('listitem')).toHaveText(['Source Serif 4', 'DM Mono Regular'])
  await expect(fonts(other).getByRole('button', { name: /^Remove/ })).toHaveCount(0)
  await expect(fonts(other).locator('.missing')).toHaveCount(0)
  await autosaved(other)
  await other.reload()
  await assets(other)
  await expect(fonts(other)).toContainText('DM Mono Regular')
  await other.getByRole('button', { name: 'Projects' }).click()
  await other.getByRole('button', { name: 'Sample' }).click()
  await assets(other)
  await expect(fonts(other).getByRole('listitem')).toHaveText(['Source Serif 4'])
})

test('the others show with their name, pointer, selection and page', async ({ page, browser }) => {
  await open(page)
  const other = await visit(browser, await share(page))
  await expect(other.getByRole('status')).toContainText('Guest')
  await other.getByRole('button', { name: 'Enter your name' }).click()
  await other.getByRole('textbox', { name: 'Your name' }).fill('Ada <b>')
  await other.keyboard.press('Enter')
  await other.keyboard.press('Escape')
  await expect(page.getByRole('button', { name: 'Ada <b>, Page 1' })).toBeVisible()
  await expect(other.getByRole('button', { name: 'Guest, Page 1' })).toBeVisible()
  const [x, y] = await screen(other, 70, 170)
  await other.mouse.move(x, y)
  await expect(page.locator('.other-pointer')).toHaveText('Ada <b>')
  const { x: px, y: py } = (await page.locator('.other-pointer').boundingBox())!
  const [ex, ey] = await screen(page, 70, 170)
  expect(Math.hypot(px - ex, py - ey)).toBeLessThan(2)
  await layers(other).getByRole('button', { name: 'Star' }).click()
  await expect(page.locator('.other-frame')).toHaveCount(1)
  await layers(other)
    .getByRole('button', { name: /^Satz sets type/ })
    .click()
  await other.keyboard.press('Enter')
  await expect(page.locator('.other-caret')).toHaveCount(1)
  await other.keyboard.press('Escape')
  await other.keyboard.press('Escape')
  await other.keyboard.press('Control+Alt+p')
  await page.getByRole('button', { name: 'Ada <b>, Page 2' }).click()
  await expect(page.getByRole('navigation', { name: 'Spreads' }).getByRole('button', { name: 'Page 2' })).toHaveAttribute('aria-pressed', 'true')
  await other.close()
  await expect(page.getByRole('group', { name: 'Others in this project' })).toHaveCount(0)
})
