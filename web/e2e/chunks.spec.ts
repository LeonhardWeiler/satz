import { expect, test, open } from './util'

test('a part of the app that does not load says so and leaves the document open', { annotation: { type: 'errors' } }, async ({ page }) => {
  await page.route(/assets\/(Overview|SettingsDialog)[^/]*\.js$/, (r) => r.abort())
  await open(page)
  const failed = page.getByRole('alertdialog', { name: 'Could not load' })
  await page.keyboard.press('.')
  await expect(failed).toContainText('Could not load this part of Satz.')
  await failed.getByRole('button', { name: 'Cancel' }).click()
  await expect(failed).toHaveCount(0)
  await expect(page.getByRole('toolbar', { name: 'Tools' })).toBeVisible()
  await page.getByRole('button', { name: 'Settings' }).click()
  await expect(failed).toBeVisible()
  await failed.getByRole('button', { name: 'Reload' }).click()
  await expect(failed).toHaveCount(0)
})
