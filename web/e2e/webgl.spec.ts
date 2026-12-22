import { choose, colors, expect, near, open, place, png, preflight, screen, test } from './util'

test('without webgl 2 the canvas shows colors and images as they are and says so', async ({ page }) => {
  await page.addInitScript(() => {
    const proto = OffscreenCanvas.prototype as unknown as { getContext: (...args: unknown[]) => unknown }
    const get = proto.getContext
    proto.getContext = function (this: unknown, ...args: unknown[]) {
      return args[0] === 'webgl2' ? null : get.apply(this, args)
    }
  })
  await open(page)
  await expect(page.getByRole('status')).toContainText('no WebGL 2')
  await choose(page.getByRole('complementary', { name: 'Properties' }).getByRole('combobox', { name: 'Color mode' }), 'CMYK')
  await place(
    page,
    png('red.png', 300, 300, () => [255, 0, 0]),
  )
  await page.getByRole('region', { name: 'Fill' }).getByRole('button', { name: 'Image settings' }).click()
  const image = page.getByRole('dialog', { name: 'Image settings' })
  await image.getByRole('textbox', { name: 'Brightness' }).fill('-100')
  await image.getByRole('textbox', { name: 'Brightness' }).press('Enter')
  await expect(image).toContainText('only in a browser with WebGL 2')
  await page.keyboard.press('Escape')
  const [x, y] = await screen(page, 70, 105)
  await expect.poll(async () => near((await colors(page, [[x, y]]))[0], [255, 0, 0])).toBe(true)
  await preflight(page)
  await expect(page.getByText('print colors only in a browser with WebGL 2')).toBeVisible()
})

test('the name and a loading bar show while the engine loads', async ({ page }) => {
  let release = () => {}
  const held = new Promise<void>((r) => (release = r))
  await page.route('**/*.wasm', async (route) => {
    await held
    await route.continue()
  })
  await page.goto('')
  await expect(page.getByRole('heading', { name: 'Satz' })).toBeVisible()
  await expect(page.getByRole('progressbar', { name: 'Loading Satz' })).toBeVisible()
  release()
  await expect(page.getByLabel('Page canvas')).toBeVisible()
  await expect(page.getByRole('progressbar')).toHaveCount(0)
})

test('a notice tells when the engine fails to load', { annotation: { type: 'errors' } }, async ({ page }) => {
  await page.route('**/*.wasm', (route) => route.abort())
  await page.goto('')
  await expect(page.getByRole('alert')).toContainText('Satz could not start')
  await expect(page.getByRole('progressbar')).toHaveCount(0)
})

test('a trap in the engine stops Satz with a notice whose button reloads it', { annotation: { type: 'errors' } }, async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as { trap?: () => void }
    const streaming = WebAssembly.instantiateStreaming
    WebAssembly.instantiateStreaming = async (...args) => {
      const out = await streaming(...args)
      const exports = out.instance.exports as Record<string, (...a: unknown[]) => unknown>
      const { engine_apply: apply } = exports
      if (w.trap || !apply) return out
      let armed = false
      w.trap = () => (armed = true)
      const trapping = (...a: unknown[]) => {
        if (armed) throw new WebAssembly.RuntimeError('call stack exhausted')
        return apply(...a)
      }
      return { module: out.module, instance: { exports: { ...exports, engine_apply: trapping } } as unknown as WebAssembly.Instance }
    }
  })
  await open(page)
  await page.evaluate(() => (window as unknown as { trap: () => void }).trap())
  await page.keyboard.press('Control+a')
  await page.keyboard.press('Delete')
  await expect(page.getByRole('alert')).toContainText('Satz stopped')
  await page.getByRole('button', { name: 'Reload' }).click()
  await expect(page.getByLabel('Page canvas')).toBeVisible()
})

test('each wasm file is fetched once and all but the full engine are preloaded', async ({ page }) => {
  const wasm: string[] = []
  page.on('request', (r) => r.url().endsWith('.wasm') && wasm.push(r.url()))
  const full = page.waitForRequest(/engine_io_bg-[\w-]+\.wasm$/)
  await open(page)
  await full
  const preloaded = await page.$$eval('link[rel=preload][as=fetch]', (links) => links.map((l) => (l as HTMLLinkElement).href))
  expect(preloaded.sort()).toEqual(wasm.filter((u) => !u.includes('engine_io_bg')).sort())
  expect(wasm).toHaveLength(2)
})
