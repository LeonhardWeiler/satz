import { join } from 'node:path'
import { writeFileSync } from 'node:fs'
import { test, expect, open, screen, drawn, showPage } from './util'
import type { Page } from '@playwright/test'

test.skip(!process.env.PERF, 'a benchmark, run with PERF=1')
test.describe.configure({ mode: 'serial' })
test.use({ trace: 'off' })

const DIR = join(import.meta.dirname, '../../target/perf')

async function ms(page: Page, name: string, runs: number, f: (i: number) => Promise<void>) {
  const cdp = process.env.PROFILE === name ? await page.context().newCDPSession(page) : null
  if (cdp) {
    await cdp.send('Profiler.enable')
    await cdp.send('Profiler.setSamplingInterval', { interval: 200 })
    await cdp.send('Profiler.start')
  }
  const measures = ['apply', 'snapshot', 'index', 'paint'] as const
  const t: Record<'total' | (typeof measures)[number], number[]> = { total: [], apply: [], snapshot: [], index: [], paint: [] }
  for (let i = 0; i < runs; i++) {
    await page.evaluate(() => performance.clearMeasures())
    const start = performance.now()
    await f(i)
    await drawn(page)
    t.total.push(performance.now() - start)
    const phases = await page.evaluate(() => performance.getEntriesByType('measure').map((m) => [m.name, m.duration] as const))
    for (const k of measures) t[k].push(phases.filter((p) => p[0] === k).reduce((s, p) => s + p[1], 0))
  }
  if (cdp) writeFileSync(join(DIR, `${name}.cpuprofile`), JSON.stringify((await cdp.send('Profiler.stop')).profile))
  return Object.fromEntries(Object.entries(t).map(([k, v]) => [k, Math.round((v.sort((a, b) => a - b).at(runs >> 1) ?? NaN) * 10) / 10]))
}

for (const n of (process.env.PAGES ?? '1,8,32').split(',').map(Number)) {
  test(`heavy ${n}`, async ({ page }) => {
    await page.addInitScript(() => delete (window as { showOpenFilePicker?: unknown }).showOpenFilePicker)
    await page.addInitScript(() => Object.assign(window, { satzPerf: true }))
    await open(page, 2000)
    const chooser = page.waitForEvent('filechooser')
    await page.keyboard.press('Control+o')
    const opening = performance.now()
    await (await chooser).setFiles(join(DIR, `heavy-${n}.satz`))
    await expect(page).toHaveTitle(`heavy-${n}.satz - Satz`)
    await drawn(page)
    const opened = Math.round(performance.now() - opening)
    const at = n === 1 ? 1 : Math.floor(n / 2)
    if (n > 1) await showPage(page, at)
    await page.mouse.move(1, 1)
    await drawn(page)
    const i = n === 1 ? undefined : at % 2 === 0 ? 0 : 1
    const shape = await screen(page, 18, 28, i)
    const out: Record<string, Record<string, number>> = { open: { total: opened } }
    out.select = await ms(page, 'select', 7, async (k) => {
      await page.mouse.click(...(k % 2 ? shape : await screen(page, 5, 5, i)))
    })
    await page.mouse.click(...shape)
    out.nudge = await ms(page, 'nudge', 11, async (k) => {
      await page.keyboard.press(k % 2 ? 'ArrowLeft' : 'ArrowRight')
    })
    out.duplicate = await ms(page, 'duplicate', 7, async () => {
      await page.keyboard.press('Control+d')
    })
    out.undo = await ms(page, 'undo', 7, async () => {
      await page.keyboard.press('Control+z')
    })
    await page.mouse.move(...shape)
    await page.mouse.down()
    out.dragStep = await ms(page, 'dragStep', 21, async (k) => {
      await page.mouse.move(shape[0] + 40 + (k % 2) * 40, shape[1] + 30)
    })
    await page.mouse.up()
    await page.keyboard.press('Control+z')
    const story = await screen(page, 140, 230, i)
    await page.mouse.dblclick(...story)
    out.keystroke = await ms(page, 'keystroke', 15, async () => {
      await page.keyboard.type('x')
    })
    await page.keyboard.press('Escape')
    await page.keyboard.press('Escape')
    await page.mouse.move(...shape)
    out.pan = await ms(page, 'pan', 21, async (k) => {
      await page.mouse.wheel(0, k % 2 ? 40 : -40)
    })
    out.pageSwitch = await ms(page, 'pageSwitch', 5, async (k) => {
      await page.keyboard.press(k % 2 ? 'PageUp' : 'PageDown')
    })
    console.log(`heavy ${n}`, JSON.stringify(out))
    writeFileSync(join(DIR, `result-${n}.json`), JSON.stringify(out))
  })
}
