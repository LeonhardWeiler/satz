import { expect, open, pixels, screen, test } from './util'

test.use({ hasTouch: true })

test('two fingers pinch to zoom and slide to pan, and one finger still uses the tool', async ({ page, context }) => {
  await open(page)
  const cdp = await context.newCDPSession(page)
  const touch = (type: 'touchStart' | 'touchMove' | 'touchEnd', points: [number, number][]) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) })
  const zoom = page.getByLabel('Zoom')
  const percent = async () => Number((await zoom.textContent())!.replace('%', ''))
  const layers = page.getByRole('tree', { name: 'Layers' }).getByRole('treeitem')
  const count = await layers.count()
  const before = await percent()
  const [x, y] = await screen(page, 100, 120)

  await touch('touchStart', [[x - 40, y]])
  await touch('touchStart', [
    [x - 40, y],
    [x + 40, y],
  ])
  for (let d = 40; d <= 120; d += 20)
    await touch('touchMove', [
      [x - d, y],
      [x + d, y],
    ])
  await touch('touchEnd', [])
  await expect.poll(percent).toBeGreaterThan(before * 2)
  await expect(layers).toHaveCount(count)

  await page.keyboard.press('Shift+1')
  await expect.poll(percent).toBe(before)
  const [wx, wy] = await screen(page, 140, 85)
  expect(await pixels(page, wx, wy, 1, 1)).toEqual([[255, 255, 255]])
  await touch('touchStart', [
    [wx, wy + 100],
    [wx, wy + 200],
  ])
  for (let d = 0; d <= 600; d += 100)
    await touch('touchMove', [
      [wx - d, wy + 100],
      [wx - d, wy + 200],
    ])
  await touch('touchEnd', [])
  expect(await percent()).toBe(before)
  await expect.poll(async () => (await pixels(page, wx, wy, 1, 1))[0]).not.toEqual([255, 255, 255])

  await page.keyboard.press('Shift+1')
  await page.keyboard.press('r')
  const [ax, ay] = await screen(page, 20, 150)
  await touch('touchStart', [[ax, ay]])
  await touch('touchMove', [[ax + 60, ay + 40]])
  await touch('touchMove', [[ax + 80, ay + 60]])
  await touch('touchEnd', [])
  await expect(layers).toHaveCount(count + 1)
})
