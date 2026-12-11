import AxeBuilder from '@axe-core/playwright'
import type { Page } from '@playwright/test'
import { expect, open, overview, test } from './util'

const scan = async (page: Page, view: string) => {
  const { violations } = await new AxeBuilder({ page }).options({ rules: { 'label-content-name-mismatch': { enabled: true } } }).analyze()
  expect(
    violations.map((v) => `${view}: ${v.id} at ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`),
    view,
  ).toEqual([])
}

test('home passes axe', async ({ page }) => {
  await page.goto('')
  await expect(page.getByRole('dialog', { name: 'Projects' })).toBeVisible()
  await scan(page, 'home')
})

test('the editor, its panel tabs, the overview and each modal pass axe', async ({ page }) => {
  await open(page)
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await scan(page, 'editor')
  await page.getByRole('tablist', { name: 'Left panel' }).getByRole('tab', { name: 'Assets' }).click()
  await scan(page, 'assets')
  await page.getByRole('tablist', { name: 'Left panel' }).getByRole('tab', { name: 'Layers' }).click()
  await overview(page)
  await scan(page, 'overview')
  await page.keyboard.press('Escape')
  for (const [keys, name] of [
    ['Control+k', 'Command palette'],
    ['Control+,', 'Settings'],
  ] as const) {
    await page.locator('canvas').first().focus()
    await page.keyboard.press(keys)
    await expect(page.getByRole('dialog', { name })).toBeVisible()
    await scan(page, name)
    await page.keyboard.press('Escape')
  }
  await page.getByRole('button', { name: 'Version history' }).click()
  await expect(page.getByRole('dialog', { name: 'Version history' })).toBeVisible()
  await scan(page, 'Version history')
})
