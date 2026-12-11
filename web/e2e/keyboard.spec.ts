import { expect, test, addPage, open, option, overview, showPage } from './util'
import { readFileSync } from 'node:fs'

test('the layers tree is one tab stop whose arrow keys move, open and close', async ({ page }) => {
  await open(page)
  const layers = page.getByRole('tree', { name: 'Layers' })
  const names = layers.locator('.layer-name')
  const group = layers.getByRole('treeitem').first()
  await expect(names.nth(0)).toHaveText('Shapes')
  await expect(names.nth(0)).toHaveAttribute('tabindex', '0')
  await expect(names.nth(1)).toHaveAttribute('tabindex', '-1')

  await names.nth(0).focus()
  await page.keyboard.press('ArrowDown')
  await expect(names.nth(1)).toBeFocused()
  await page.keyboard.press('ArrowUp')
  await expect(names.nth(0)).toBeFocused()
  await expect(group).toHaveAttribute('aria-expanded', 'true')
  await page.keyboard.press('ArrowLeft')
  await expect(group).toHaveAttribute('aria-expanded', 'false')
  await page.keyboard.press('ArrowRight')
  await expect(group).toHaveAttribute('aria-expanded', 'true')
  await page.keyboard.press('ArrowRight')
  await expect(names.nth(1)).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await expect(layers.getByRole('treeitem', { level: 2 }).first()).toHaveAttribute('aria-expanded', 'false')
  await page.keyboard.press('ArrowLeft')
  await expect(names.nth(0)).toBeFocused()

  await page.keyboard.press('Enter')
  await expect(group).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('Tab')
  await expect(layers.locator(':focus')).toHaveCount(0)
})

test('the page overview is one tab stop; arrows select a page and Alt with an arrow moves it', async ({ page }) => {
  await open(page)
  const row = (n: number) => option(page, n)
  await addPage(page)
  await addPage(page)
  const pages = await overview(page)
  await expect(pages.getByRole('listbox', { name: 'Pages' })).toBeFocused()
  await expect(row(3)).toHaveAttribute('aria-selected', 'true')

  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('ArrowUp')
  await expect(row(1)).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('ArrowDown')
  await expect(row(2)).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('ArrowLeft')
  await expect(row(1)).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('ArrowRight')
  await expect(row(2)).toHaveAttribute('aria-selected', 'true')
  await expect(row(1)).toHaveAttribute('aria-selected', 'false')

  await showPage(page, 1)
  await overview(page)
  await page.keyboard.press('Alt+ArrowDown')
  await expect(row(2)).toHaveAttribute('aria-current', 'page')
  await expect(row(2)).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('Alt+ArrowRight')
  await expect(row(3)).toHaveAttribute('aria-current', 'page')
  await page.keyboard.press('Alt+ArrowUp')
  await expect(row(2)).toHaveAttribute('aria-current', 'page')
  await expect(row(2)).toHaveAttribute('aria-selected', 'true')
})

test('the arrow keys move through a context menu', async ({ page }) => {
  await open(page)
  await addPage(page)
  await overview(page)
  await option(page, 1).click({ button: 'right' })
  const item = (name: string) => page.getByRole('menuitem', { name })
  await expect(item('Insert page')).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(item('Duplicate page')).toBeFocused()
  await page.keyboard.press('ArrowUp')
  await expect(item('Insert page')).toBeFocused()
})

test('no shortcut, copy, cut, paste or context menu reaches the document behind a modal dialog', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await open(page)
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Sun', exact: true }).click()
  await page.keyboard.press('Control+c')
  const state = () =>
    page.evaluate(() => [
      document.querySelector('[aria-label="Page canvas"]')!.getAttribute('data-sheets'),
      [...document.querySelectorAll('.layers .layer-name')].map((n) => n.textContent + n.closest('[aria-selected]')!.getAttribute('aria-selected')),
      document.title,
    ])
  const before = await state()
  const press = (keys: string) =>
    page.keyboard.press(
      keys
        .split(' ')
        .map((k) => ({ Ctrl: 'Control', PgDn: 'PageDown', PgUp: 'PageUp', Del: 'Delete', '+': 'Equal' })[k] ?? k)
        .join('+'),
    )
  const modals: [string, () => Promise<void>][] = [
    ['Projects', () => page.getByRole('button', { name: 'Projects' }).click()],
    ['New document', () => press('Ctrl Alt N')],
    ['Version history', () => press('Ctrl Alt Z')],
    ['Command palette', () => press('Ctrl K')],
    ['Settings', () => press('Ctrl ,')],
  ]
  for (const [name, show] of modals) {
    const dialog = page.getByRole('dialog', { name })
    await show()
    await expect(dialog).toBeVisible()
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
    for (const [, keys = ''] of readFileSync('src/commands.ts', 'utf8').matchAll(/keys: '([^']+)'/g)) await press(keys)
    for (const k of ['Control+x', 'Control+v', 'Control+c']) await page.keyboard.press(k)
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
    for (const k of ['Control+x', 'Control+v']) await page.keyboard.press(k)
    await dialog.click({ button: 'right', position: { x: 2, y: 2 } })
    await expect(dialog).toBeVisible()
    expect(await state(), name).toEqual(before)
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()
  }
})
