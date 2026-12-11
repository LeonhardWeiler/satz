import { expect, test, autosaved, choose, colors, drag, drawn, MM, near, open, pixels, screen, steady } from './util'

test('moving a gradient layer leaves the page and the handles alone', async ({ page }) => {
  await open(page)
  const sun = await screen(page, 23, 37)
  await page.keyboard.down('Control')
  await drag(page, sun, [sun[0] + 40, sun[1]])
  await page.keyboard.up('Control')
  await expect(page.getByRole('complementary', { name: 'Properties' }).getByRole('heading', { level: 2 })).toHaveText('Sun')

  const [wx, wy] = await screen(page, 140, 85)
  for (const p of await pixels(page, wx, wy, 4, 4)) expect(p).toEqual([255, 255, 255])
  const [tx, ty] = await screen(page, 23, 22)
  const edge = await pixels(page, tx + 40 - 1, ty - 3, 3, 7)
  expect(edge.some((p) => near(p, [77, 124, 255]))).toBe(true)
})

test('a click beside the pages with a tool picks the move tool, a drag from there draws', async ({ page }) => {
  await open(page)
  const tools = page.getByRole('toolbar', { name: 'Tools' })
  const items = page.getByRole('tree', { name: 'Layers' }).getByRole('treeitem')
  const before = await items.count()
  await page.keyboard.press('r')
  const [x, y] = await screen(page, -20, 50)
  await page.mouse.click(x, y)
  await expect(tools.getByRole('button', { name: 'Move', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await expect(items).toHaveCount(before)
  await page.keyboard.press('r')
  await drag(page, [x, y], await screen(page, 10, 70))
  await expect(items).toHaveCount(before + 1)
})

test('a line moves when dragged in the middle and changes one end at a time', async ({ page }) => {
  await open(page)
  const layout = page.getByRole('region', { name: 'Layout' })
  const field = (title: string) => layout.getByTitle(title).getByRole('textbox')
  const [ax, ay] = await screen(page, 30, 86)
  const [bx] = await screen(page, 90, 86)
  await page.keyboard.press('l')
  await page.mouse.move(ax, ay)
  await page.mouse.down()
  await page.mouse.move(bx, ay, { steps: 4 })
  const end = await pixels(page, ax - 6, ay - 6, 12, 12)
  expect(end.some(([r, g, b]) => b > 200 && r < 100 && g > 100)).toBe(true)
  await page.mouse.up()
  await expect(field('Length in mm')).toHaveValue('60')
  await expect(field('Angle in °')).toHaveValue('0')
  const y = await field('Y in mm').inputValue()

  await drag(page, [(ax + bx) / 2, ay], [(ax + bx) / 2, ay + 20])
  await expect(field('Y in mm')).not.toHaveValue(y)
  await expect(field('Length in mm')).toHaveValue('60')
  await expect(field('Angle in °')).toHaveValue('0')
  await expect(field('X in mm')).toHaveValue('30')

  await drag(page, [bx, ay + 20], [bx, ay - 40])
  await expect(field('X in mm')).toHaveValue('30')
  await expect(field('Angle in °')).not.toHaveValue('0')

  await field('Angle in °').fill('90')
  await field('Angle in °').press('Enter')
  await expect(field('Length in mm')).not.toHaveValue('60')
  await expect(field('X in mm')).toHaveValue('30')
})

test('a line turns about its middle when dragged beyond an end', async ({ page }) => {
  await open(page)
  const layout = page.getByRole('region', { name: 'Layout' })
  const field = (title: string) => layout.getByTitle(title).getByRole('textbox')
  const [ax, ay] = await screen(page, 30, 86)
  const [bx] = await screen(page, 90, 86)
  await page.keyboard.press('l')
  await drag(page, [ax, ay], [bx, ay])
  const [, by] = await screen(page, 60, 116)
  await drag(page, [bx + 8, ay], [(ax + bx) / 2, by])
  await expect(field('Length in mm')).toHaveValue('60')
  await expect(field('X in mm')).toHaveValue('60')
  await expect(field('Y in mm')).toHaveValue('56')
})

test('property sections space their rows evenly and size their controls alike', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const layers = page.getByRole('tree', { name: 'Layers' })
  const expectEven = async () => {
    const sections = await panel.evaluate((el) =>
      [...el.querySelectorAll('.section')].map((s) => {
        const r = s.getBoundingClientRect()
        const kids = [...s.children].filter((c) => c.getClientRects().length).map((c) => c.getBoundingClientRect())
        return {
          name: s.getAttribute('aria-label'),
          top: (kids[0]?.top ?? NaN) - r.top - parseFloat(getComputedStyle(s).borderTopWidth),
          bottom: r.bottom - parseFloat(getComputedStyle(s).borderBottomWidth) - kids.at(-1)!.bottom,
          gaps: kids.slice(1).map((k, i) => k.top - (kids[i]?.bottom ?? NaN)),
          heights: [...s.querySelectorAll('.field, .select, .segmented, .specimen')].map((c) => c.getBoundingClientRect().height),
        }
      }),
    )
    for (const s of sections) {
      expect(s.bottom, s.name!).toBeCloseTo(s.top, 0)
      for (const g of s.gaps) expect(g, s.name!).toBeCloseTo(8, 0)
      for (const h of s.heights) expect(h, s.name!).toBe(28)
    }
  }
  await expectEven()
  await layers.getByRole('button', { name: 'Rectangle', exact: true }).first().click()
  await expectEven()
  await panel.getByRole('button', { name: 'Add stroke' }).click()
  await panel.getByRole('button', { name: 'Add effect' }).click()
  await expectEven()
  await layers.getByRole('button', { name: 'Frame', exact: true }).click()
  await expectEven()
  await layers.getByRole('button', { name: /^Satz sets type/ }).click()
  await expectEven()
})

test('ctrl+alt+m on several layers makes a mask group under the highest', async ({ page }) => {
  await open(page)
  const layers = page.getByRole('tree', { name: 'Layers' })
  const masks = layers.getByTitle('Mask', { exact: true })
  const group = layers.getByRole('button', { name: 'Mask group', exact: true })
  await expect(masks).toHaveCount(1)
  await expect(layers.getByTitle('Masked by Mask')).toHaveCount(1)

  await layers.getByRole('button', { name: /^Satz sets type/ }).click()
  await layers.getByRole('button', { name: 'Frame', exact: true }).click({ modifiers: ['Control'] })
  await page.keyboard.press('Control+Alt+m')
  await expect(group).toHaveCount(1)
  await expect(masks).toHaveCount(2)
  await expect(layers.getByTitle('Masked by Frame')).toHaveCount(1)

  await page.keyboard.press('Control+z')
  await expect(group).toHaveCount(0)
  await expect(masks).toHaveCount(1)
})

test('a selected masked layer is dragged where the mask hides it', async ({ page }) => {
  await open(page)
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Stripes', exact: true }).click()
  const field = page.getByRole('region', { name: 'Layout' }).getByTitle('X in mm').getByRole('textbox')
  await expect(field).toHaveValue('8')
  const from = await screen(page, 9, 57)
  const [to] = await screen(page, 19, 57)
  await page.keyboard.down('Control')
  await drag(page, from, [to, from[1]])
  await page.keyboard.up('Control')
  await expect(field).toHaveValue('18')
})

test('holding ctrl hovers the deepest layer under the pointer', async ({ page }) => {
  await open(page)
  const [x, y] = await screen(page, 23, 52)
  const accent = async () => (await pixels(page, x - 1, y - 3, 3, 7)).some((p) => near(p, [77, 124, 255]))
  await page.mouse.move(x, y - 20)
  expect(await accent()).toBe(false)
  await page.keyboard.down('Control')
  expect(await accent()).toBe(true)
  await page.keyboard.up('Control')
  expect(await accent()).toBe(false)
})

test('the cursor follows keyboard edits without a pointer move', async ({ page }) => {
  await open(page)
  const canvas = page.getByLabel('Page canvas')
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await page.mouse.move(...(await screen(page, 74, 77)))
  await expect(canvas).toHaveCSS('cursor', 'ns-resize')
  await page.keyboard.press('Delete')
  await expect(canvas).not.toHaveCSS('cursor', 'ns-resize')
})

test('the selection box takes in the stroke outside the frame', async ({ page }) => {
  await open(page)
  const canvas = page.getByLabel('Page canvas')
  const panel = page.getByRole('complementary', { name: 'Properties' })
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  await panel.getByRole('button', { name: 'Add stroke' }).click()
  const weight = panel.getByRole('textbox', { name: 'Stroke weight' })
  await weight.fill(String(10 * MM))
  await weight.press('Enter')
  await panel.getByRole('region', { name: 'Stroke', exact: true }).getByRole('button', { name: 'Stroke options' }).click()
  await panel.getByRole('radiogroup', { name: 'Stroke position' }).getByRole('radio', { name: 'Outside' }).click()
  await page.mouse.move(...(await screen(page, 74, 87)))
  await expect(canvas).toHaveCSS('cursor', 'ns-resize')
  await page.mouse.move(...(await screen(page, 74, 77)))
  await expect(canvas).not.toHaveCSS('cursor', 'ns-resize')
})

test('resize cursors turn with the layer', async ({ page }) => {
  await open(page)
  const canvas = page.getByLabel('Page canvas')
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const field = (title: string) => panel.getByTitle(title, { exact: true }).getByRole('textbox')
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).last().click()
  const num = async (t: string) => Number(await field(t).inputValue())
  const [x, y, w, h] = await Promise.all([num('X in mm'), num('Y in mm'), num('W in mm'), num('H in mm')])
  const top = async (degrees: number) => {
    await field('Rotation in °').fill(String(degrees))
    await field('Rotation in °').press('Enter')
    const r = (degrees * Math.PI) / 180
    await page.mouse.move(...(await screen(page, x + w / 2 - (h / 2) * Math.sin(r), y + h / 2 - (h / 2) * Math.cos(r))))
  }
  await top(90)
  await expect(canvas).toHaveCSS('cursor', 'ew-resize')
  await top(30)
  await expect(canvas).toHaveCSS('cursor', /url.*rotate\(-120/)
})

test('typed values round to two decimals and stay within the bounds of their field', async ({ page }) => {
  await open(page)
  const layers = page.getByRole('tree', { name: 'Layers' })
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const field = (title: string) => panel.getByTitle(title, { exact: true }).getByRole('textbox')
  const rects = layers.getByRole('button', { name: 'Rectangle', exact: true })
  const type = async (title: string, value: string) => {
    await field(title).fill(value)
    await field(title).press('Enter')
  }

  await rects.first().click()
  await type('X in mm', '10.004')
  await rects.last().click()
  await type('X in mm', '10')
  await rects.first().click({ modifiers: ['Control'] })
  await expect(field('X in mm')).toHaveValue('10')

  await layers.getByRole('button', { name: /^Satz sets type/ }).click()
  await type('Font size in pt', '0.05')
  await expect(field('Font size in pt')).toHaveValue('0.1')
  await page.keyboard.press('Control+z')
  await expect(field('Font size in pt')).toHaveValue('14')
  await type('Opacity in %', '150')
  await expect(field('Opacity in %')).toHaveValue('100')
  await expect(layers.getByRole('button', { name: 'Rectangle', exact: true })).toHaveCount(2)
})

test('a rectangle typed to height 0 keeps the least size', async ({ page }) => {
  await open(page)
  const panel = page.getByRole('complementary', { name: 'Properties' })
  const field = (title: string) => panel.getByTitle(title, { exact: true }).getByRole('textbox')
  await page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Rectangle', exact: true }).first().click()
  await field('H in mm').fill('0')
  await field('H in mm').press('Enter')
  await expect(field('H in mm')).toHaveValue('0.01')
})

test('undo finishes an open pen path and waits for a drag to end', async ({ page }) => {
  const errors: Error[] = []
  page.on('pageerror', (e) => errors.push(e))
  await open(page)
  const vectors = page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Vector', exact: true })
  const x = page.getByRole('region', { name: 'Layout' }).getByTitle('X in mm').getByRole('textbox')

  await page.keyboard.press('p')
  await page.mouse.click(...(await screen(page, 30, 86)))
  await expect(page.locator('.status')).toHaveText(/Enter finishes/)
  await page.mouse.click(...(await screen(page, 60, 88)))
  await page.keyboard.press('Control+z')
  await expect(page.locator('.status')).toBeEmpty()
  await page.mouse.click(...(await screen(page, 90, 86)))
  await expect(vectors).toHaveCount(0)

  await page.keyboard.press('v')
  const [rx, ry] = await screen(page, 74, 7)
  await page.mouse.move(rx, ry)
  await page.mouse.down()
  await expect(x).toHaveValue('-3')
  await page.mouse.move(rx + 30, ry, { steps: 3 })
  await page.keyboard.press('Control+z')
  await page.mouse.move(rx + 60, ry, { steps: 3 })
  await page.mouse.up()
  await expect(x).not.toHaveValue('-3')
  await page.keyboard.press('Control+z')
  await expect(x).toHaveValue('-3')
  expect(errors).toEqual([])
})

test('mixed values fit their fields', async ({ page }) => {
  await open(page)
  const layers = page.getByRole('tree', { name: 'Layers' })
  const rects = layers.getByRole('button', { name: 'Rectangle', exact: true })
  const opacity = page.getByRole('complementary', { name: 'Properties' }).getByRole('textbox', { name: 'Opacity in %', exact: true })
  await rects.first().click()
  await opacity.fill('50')
  await opacity.press('Enter')
  await rects.last().click({ modifiers: ['Control'] })
  await expect(opacity).toHaveValue('Mixed')
  expect(await opacity.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
})

test('dropping a group onto its own child changes nothing', async ({ page }) => {
  const errors: Error[] = []
  page.on('pageerror', (e) => errors.push(e))
  await open(page)
  const layers = page.getByRole('tree', { name: 'Layers' })
  await layers.getByRole('button', { name: 'Sun' }).click()
  await page.keyboard.press('Control+g')
  const group = layers.getByRole('button', { name: 'Group', exact: true })
  const sun = layers.getByRole('button', { name: 'Sun' })
  const item = layers.getByRole('treeitem', { name: 'Sun' })
  const level = (await item.getAttribute('aria-level'))!
  await group.dragTo(sun)
  await expect(item).toHaveAttribute('aria-level', level)
  await expect(layers.locator('[data-drop]')).toHaveCount(0)
  expect(errors).toEqual([])
})

test('clicking a panel while drawing with the pen keeps the path one undo step', async ({ page }) => {
  await open(page)
  const items = page.getByRole('tree', { name: 'Layers' }).getByRole('treeitem')
  const count = await items.count()
  await page.keyboard.press('p')
  await page.mouse.click(...(await screen(page, 120, 100)))
  await page.mouse.click(...(await screen(page, 140, 120)))
  await page.getByRole('complementary', { name: 'Properties' }).getByRole('heading', { level: 2 }).click()
  await page.mouse.click(...(await screen(page, 120, 140)))
  await expect(items).toHaveCount(count + 1)
  await page.keyboard.press('Control+z')
  await expect(items).toHaveCount(count)
})

test('space activates a focused layer button', async ({ page }) => {
  await open(page)
  const sun = page.getByRole('tree', { name: 'Layers' }).getByRole('button', { name: 'Sun' })
  await sun.focus()
  await page.keyboard.press('Space')
  await expect(page.getByRole('complementary', { name: 'Properties' }).getByRole('heading', { level: 2 })).toHaveText('Sun')
})

test('a held space ends when the window loses focus', async ({ page }) => {
  await open(page)
  const canvas = page.getByLabel('Page canvas')
  await canvas.focus()
  await page.keyboard.down('Space')
  await expect(canvas).toHaveAttribute('data-space')
  await page.evaluate(() => window.dispatchEvent(new FocusEvent('blur')))
  await expect(canvas).not.toHaveAttribute('data-space')
  await page.keyboard.up('Space')
})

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
