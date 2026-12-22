import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { expect, test, open } from './util'

test.use({ serviceWorkers: 'allow' })

test('satz installs and opens again offline', async ({ page, context }) => {
  await open(page)
  await page.evaluate(() => navigator.serviceWorker.ready)
  await expect(page.locator('link[rel=manifest]')).toHaveAttribute('href', '/manifest.webmanifest')
  await context.setOffline(true)
  await page.reload()
  await expect(page.getByRole('tree', { name: 'Layers' })).toBeVisible()
})

test('a reload after a deploy shows the new version, a tab from before still gets its files', async ({ page }) => {
  let version = 0
  const worker = readFileSync(new URL('../sw.js', import.meta.url), 'utf8')
  const server = createServer(({ url }, res) => {
    const files: Record<string, [string, string]> = {
      '/': ['text/html', `version ${version}`],
      '/sw.js': ['text/javascript', `const CACHE = 'satz-${version}'\nconst FILES = ['/', '/chunk-${version}']\n${worker}`],
      [`/chunk-${version}`]: ['text/plain', `chunk ${version}`],
    }
    const [type, body] = files[url!] ?? ['text/plain', 'missing']
    res.writeHead(200, { 'content-type': type, 'cache-control': 'no-cache' }).end(body)
  })
  await new Promise<void>((done) => server.listen(0, done))
  await page.goto(`http://localhost:${(server.address() as AddressInfo).port}/`)
  for (version = 1; version <= 3; version++) {
    await page.evaluate(
      () =>
        new Promise((done) => {
          navigator.serviceWorker.oncontrollerchange = done
          void navigator.serviceWorker.register('/sw.js').then((r) => r.update())
        }),
    )
    if (version > 1) expect(await page.evaluate((v) => fetch(`/chunk-${v}`).then((r) => r.text()), version - 1)).toBe(`chunk ${version - 1}`)
    await page.reload()
    await expect(page.locator('body')).toHaveText(`version ${version}`)
  }
  server.close()
})
