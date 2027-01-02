import { expect, test, autosaved, choose, colors, drag, drawn, MM, near, open, pixels, screen, steady } from './util'

test('side panels are resized at their inner edge and keep their size after a reload, and a double click resets them', async ({ page }) => {
  await open(page)
  const right = page.getByRole('complementary', { name: 'Properties' })
  const box = (await right.boundingBox())!
  await drag(page, [box.x + 2, box.y + 300], [box.x - 98, box.y + 300])
  const width = async () => Math.round((await right.boundingBox())!.width)
  await expect.poll(width).toBe(Math.round(box.width) + 100)
  await autosaved(page, false)
  await page.reload()
  await expect.poll(width).toBe(Math.round(box.width) + 100)
  await page.mouse.dblclick(box.x - 98, box.y + 300)
  await expect.poll(width).toBe(Math.round(box.width))
  await page.reload()
  await expect.poll(width).toBe(Math.round(box.width))
})

test('the canvas scrolls no further than 20000 mm from the page', async ({ page }) => {
  await open(page)
  const middle = await screen(page, 74, 105)
  const [before] = await colors(page, [middle])
  await page.mouse.move(...middle)
  await page.mouse.wheel(1e7, 0)
  await page.mouse.wheel(-1e7, 0)
  await page.mouse.move(1, 1)
  await expect.poll(async () => (await colors(page, [middle]))[0]).not.toEqual(before)
})

test('the centre of one of several selected layers dragged onto another swaps their places', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page.keyboard.press('r')
  await drag(page, await screen(page, 20, 20), await screen(page, 40, 40))
  await page.keyboard.press('r')
  await drag(page, await screen(page, 60, 30), await screen(page, 80, 60))
  await page
    .getByRole('tree', { name: 'Layers' })
    .getByRole('button', { name: 'Rectangle' })
    .nth(1)
    .click({ modifiers: ['Control'] })
  await drag(page, await screen(page, 70, 45), await screen(page, 30, 30))
  await page.keyboard.press('Escape')
  await page.mouse.click(...(await screen(page, 65, 35)))
  await expect(panel.getByRole('textbox', { name: 'X in mm' })).toHaveValue('60')
  await expect(panel.getByRole('textbox', { name: 'W in mm' })).toHaveValue('20')
})

test('a click on the centre of a layer over another swaps nothing', async ({ page }) => {
  await open(page)
  await page.keyboard.press('r')
  await drag(page, await screen(page, 20, 20), await screen(page, 60, 60))
  await page.keyboard.press('r')
  await drag(page, await screen(page, 30, 30), await screen(page, 80, 60))
  const rects = page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle' })
  await rects.nth(1).click({ modifiers: ['Control'] })
  await page.mouse.click(...(await screen(page, 55, 45)))
  await rects.first().click()
  await expect(page.getByRole('complementary', { name: 'Properties' }).getByRole('textbox', { name: 'X in mm' })).toHaveValue('30')
})

test('the centre of a layer in a selected group dragged onto another in it swaps their places', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const tree = page.getByRole('tree', { name: 'Layers' })
  await page.keyboard.press('r')
  await drag(page, await screen(page, 20, 20), await screen(page, 40, 40))
  await page.keyboard.press('r')
  await drag(page, await screen(page, 60, 30), await screen(page, 80, 60))
  await tree
    .getByRole('button', { name: 'Rectangle' })
    .nth(1)
    .click({ modifiers: ['Control'] })
  await page.keyboard.press('Control+g')
  await tree.getByRole('button', { name: 'Rectangle', exact: true }).first().click()
  const x = await panel.getByRole('textbox', { name: 'X in mm' }).inputValue()
  await expect(page.locator('.swap')).toHaveCount(0)
  await tree.getByRole('button', { name: 'Group', exact: true }).click()
  await page.mouse.move(...(await screen(page, 50, 40)))
  await expect(page.locator('.swap')).toHaveCount(2)
  await drag(page, await screen(page, 30, 30), await screen(page, 70, 45))
  await tree.getByRole('button', { name: 'Rectangle', exact: true }).first().click()
  await expect(panel.getByRole('textbox', { name: 'X in mm' })).toHaveValue(x === '60' ? '20' : '60')
})

test('a marquee outlines the lines it selects along the line, not around its box', async ({ page }) => {
  await open(page)
  await page.keyboard.press('l')
  await drag(page, await screen(page, 40, 100), await screen(page, 60, 120))
  await page.keyboard.press('Escape')
  await page.mouse.move(...(await screen(page, 5, 92)))
  await page.mouse.down()
  await page.mouse.move(...(await screen(page, 65, 125)), { steps: 4 })
  const accent = async (x: number, y: number) => {
    const [sx, sy] = await screen(page, x, y)
    return (await pixels(page, sx - 2, sy - 2, 5, 5)).some((p) => near(p, [77, 124, 255]))
  }
  expect(await accent(60, 100)).toBe(false)
  await page.mouse.up()
})

test('a marquee held at the edge of the canvas scrolls it until released', async ({ page }) => {
  await open(page)
  const box = (await page.getByLabel('Page canvas').boundingBox())!
  const middle = await screen(page, 74, 105)
  const [before] = await colors(page, [middle])
  await page.mouse.move(box.x + 5, box.y + box.height / 2)
  await page.mouse.down()
  await page.mouse.move(box.x + 40, box.y + box.height - 4, { steps: 4 })
  await expect.poll(async () => (await colors(page, [middle]))[0]).not.toEqual(before)
  await page.mouse.up()
  await steady(() => colors(page, [middle]))
})

test('a layer dragged to the edge of the canvas moves on as the canvas scrolls', async ({ page }) => {
  await open(page)
  await page.keyboard.press('r')
  await drag(page, await screen(page, 20, 40), await screen(page, 60, 80))
  const box = (await page.getByLabel('Page canvas').boundingBox())!
  const [x, y] = await screen(page, 40, 60)
  const mm = (await screen(page, 40, 61))[1] - y
  const bottom = box.y + box.height - 4
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x, bottom, { steps: 4 })
  const top = page.getByRole('complementary', { name: 'Properties' }).getByRole('region', { name: 'Layout' }).getByRole('textbox', { name: 'Y in mm' })
  await expect.poll(async () => Number(await top.inputValue())).toBeGreaterThan(40 + (bottom - y) / mm + 10)
  await page.mouse.up()
})

test('hiding a panel fits a fitted page again and leaves a zoomed one where it is on screen', async ({ page }) => {
  await open(page)
  const sun = async (at?: readonly [number, number]) => {
    const [x, y] = at ?? (await screen(page, 23, 37))
    return pixels(page, x - 20, y - 20, 40, 40)
  }
  for (const key of ['Alt+1', 'Alt+2']) {
    await page.keyboard.press(key)
    const shown = await steady(sun)
    await page.keyboard.press('Shift+1')
    expect(await steady(sun), `fitted ${key}`).toEqual(shown)
  }
  for (const key of ['Alt+1', 'Alt+2']) await page.keyboard.press(key)
  await page.keyboard.press('Control+=')
  const at = await steady(() => screen(page, 23, 37))
  const before = await steady(() => sun(at))
  for (const key of ['Alt+1', 'Alt+2', 'Shift+R', 'Shift+W']) {
    await page.keyboard.press(key)
    expect(
      (await steady(() => sun(at))).every((p, i) => before[i] !== undefined && near(p, before[i])),
      key,
    ).toBe(true)
  }
})

test('a guide dragged out of the ruler shows on the page, layers snap to it and dragging it back removes it', async ({ page }) => {
  await open(page)
  const ruler = (await page.locator('.ruler-x').boundingBox())!
  const [x, y] = await screen(page, 100, 50)
  const blue = async () => {
    const shown = await colors(
      page,
      [-1, 0, 1].map((d) => [x, Math.round(y) + d] as const),
    )
    return shown.some(([r, , b]) => b > r)
  }
  expect(await blue()).toBe(false)
  await drag(page, [x, ruler.y + ruler.height / 2], [x, y])
  await page.mouse.move(1, 1)
  expect(await blue()).toBe(true)

  await page.keyboard.press('r')
  await drag(page, await screen(page, 120, 51), await screen(page, 135, 70))
  await expect(page.getByRole('complementary', { name: 'Properties' }).getByRole('textbox', { name: 'Y in mm' })).toHaveValue('50')

  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await drag(page, [x, y], [x, ruler.y + ruler.height / 2])
  await page.mouse.move(1, 1)
  expect(await blue()).toBe(false)
})

test('a guide snaps to the middle of the page unless ctrl is held', async ({ page }) => {
  await open(page)
  const ruler = (await page.locator('.ruler-x').boundingBox())!
  const [x, y] = await screen(page, 20, 105)
  const [, near] = await screen(page, 20, 104.4)
  const blue = async () => (await colors(page, [[x, Math.round(y)]])).some(([r, , b]) => b > r)
  await drag(page, [x, ruler.y + ruler.height / 2], [x, near])
  await page.mouse.move(1, 1)
  expect(await blue()).toBe(true)
  await page.keyboard.press('Control+z')
  await page.keyboard.down('Control')
  await drag(page, [x, ruler.y + ruler.height / 2], [x, near])
  await page.keyboard.up('Control')
  await page.mouse.move(1, 1)
  expect(await blue()).toBe(false)
})

test('a guide runs across the canvas, is picked and dragged beside the page and delete removes it', async ({ page }) => {
  await open(page)
  const ruler = (await page.locator('.ruler-x').boundingBox())!
  const [x, y] = await screen(page, 100, 50)
  const [ox] = await screen(page, -10, 50)
  const blue = async (at: number, by = y) => {
    const shown = await colors(
      page,
      [-1, 0, 1].map((d) => [at, Math.round(by) + d] as const),
    )
    return shown.some(([r, , b]) => b > r)
  }
  await drag(page, [x, ruler.y + ruler.height / 2], [x, y])
  await page.mouse.move(1, 1)
  expect(await blue(ox)).toBe(true)
  await page.mouse.move(ox, y + 40)
  await page.mouse.move(ox, y)
  await expect(page.locator('.marks line.guide')).toHaveCount(1)
  await page.mouse.move(ox, y + 40)
  await expect(page.locator('.marks line.guide')).toHaveCount(0)

  const [, y2] = await screen(page, 0, 60)
  await drag(page, [ox, y], [ox, y2])
  await page.mouse.move(1, 1)
  expect(await blue(x, y2)).toBe(true)
  expect(await blue(x)).toBe(false)
  await page.keyboard.press('Delete')
  await page.mouse.move(1, 1)
  expect(await blue(x, y2)).toBe(false)

  await page.keyboard.press('Control+z')
  await page.mouse.move(1, 1)
  expect(await blue(x, y2)).toBe(true)
  await page.mouse.click(ox, y2)
  await page.mouse.click(ox, y2 + 80)
  await page.keyboard.press('Delete')
  await page.mouse.move(1, 1)
  expect(await blue(x, y2)).toBe(true)
})

test('a stroke runs dashed', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Add stroke' }).click()
  const weight = panel.getByRole('textbox', { name: 'Stroke weight' })
  await weight.fill(String(2 * MM))
  await weight.press('Enter')
  const [x, y] = await screen(page, 74, 76)
  const dark = async () => (await pixels(page, x - 60, y, 120, 1)).filter((p) => Math.max(...p) < 128).length
  await expect.poll(dark).toBe(120)
  await choose(panel.getByRole('combobox', { name: 'Line style' }), 'Dashed')
  await expect.poll(dark).toBeLessThan(100)
  await expect.poll(dark).toBeGreaterThan(40)
  await expect(panel.getByRole('checkbox', { name: 'Overprint stroke' })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await choose(panel.getByRole('combobox', { name: 'Color mode' }), 'CMYK')
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('checkbox', { name: 'Overprint stroke' }).check()
  await expect(panel.getByRole('checkbox', { name: 'Overprint stroke' })).toBeChecked()
})

test('a layer on the pasteboard is drawn', async ({ page }) => {
  await open(page)
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Sun' }).click()
  const layout = page.getByRole('region', { name: 'Layout' })
  const value = async (t: string) => Number(await layout.getByTitle(`${t} in mm`).getByRole('textbox').inputValue())
  const [y, w, h] = [await value('Y'), await value('W'), await value('H')]
  await layout
    .getByTitle('X in mm')
    .getByRole('textbox')
    .fill(String(-w / 2 - 8))
  await page.keyboard.press('Enter')
  const [sun, board] = await colors(page, [await screen(page, -8, y + h / 2), await screen(page, -8, y - 10)])
  expect(near(sun, board)).toBe(false)
})

test('resizing shows the size under the box and turning the angle at the pointer', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const field = (title: string) => panel.getByTitle(title, { exact: true }).getByRole('textbox')
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  const num = async (t: string) => Number(await field(t).inputValue())
  const [x, y, w, h] = await Promise.all([num('X in mm'), num('Y in mm'), num('W in mm'), num('H in mm')])
  const note = page.locator('.marks text.note')
  const [cx, cy] = await screen(page, x + w, y + h)
  await page.mouse.move(cx, cy)
  await page.mouse.down()
  await page.mouse.move(cx + 20, cy + 20, { steps: 4 })
  await expect(note).toContainText(' × ')
  await page.mouse.up()
  await expect(note).toHaveCount(0)
  const [mx, my] = await screen(page, x + w / 2, y + h / 2)
  const [ex, ey] = await screen(page, x + w, y + h)
  const [sx, sy] = [ex + 30, ey + 30]
  await page.mouse.move(sx, sy)
  await page.mouse.down()
  await page.mouse.move(mx - (sy - my), my + (sx - mx), { steps: 8 })
  await drawn(page)
  await expect(note).toHaveText(/^\d+°$/)
  const shown = parseInt((await note.textContent())!)
  await page.mouse.up()
  expect(Math.round(Number(await field('Rotation in °').inputValue()))).toBe(shown)
})
