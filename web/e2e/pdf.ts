import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { type Page } from '@playwright/test'
import { PNG } from 'pngjs'
import { fitView } from '../src/renderer'
import { drawn, exportButton, expect } from './util'
const EDGE = 4
const BLOCK = 4
const BACKGROUND = [0x0a, 0x0a, 0x0a]
const MAX_DIFF = 48
const MAX_SHARE = 0.0005
export const MAX_SHARE_DARK = 0.005

export function pageBox(xml: string, name: string) {
  const m = new RegExp(`<${name} l="([\\d.]+)" b="([\\d.]+)" r="([\\d.]+)" t="([\\d.]+)"`).exec(xml)!
  const [l = NaN, b = NaN, r = NaN, t = NaN] = m.slice(1).map(Number)
  return { l, b, r, t }
}

function sheet(pdf: string, n: number) {
  const boxes = execFileSync('mutool', ['pages', pdf, String(n)]).toString()
  const bleedBox = pageBox(boxes, 'BleedBox')
  const trimBox = pageBox(boxes, 'TrimBox')
  return { x: 0, width: trimBox.r - trimBox.l, height: trimBox.t - trimBox.b, bleed: trimBox.l - bleedBox.l }
}

export async function exportPdf(page: Page) {
  const pdf = join(mkdtempSync(join(tmpdir(), 'satz-')), 'satz.pdf')
  const download = page.waitForEvent('download')
  await (await exportButton(page)).click()
  await (await download).saveAs(pdf)
  await page.keyboard.press('Escape')
  await page.keyboard.press('Shift+1')
  return pdf
}

export async function expectCanvasMatchesPdf(page: Page, n = 1, spread: readonly number[] = [n], pdf?: string, maxShare = MAX_SHARE) {
  const canvas = (await page.getByLabel('Page canvas').boundingBox())!
  pdf ??= await exportPdf(page)
  const dir = mkdtempSync(join(tmpdir(), 'satz-'))

  const sheets = spread.map((k) => sheet(pdf, k))
  const [first] = sheets
  if (first && sheets.length === 2) first.x = -first.width
  const own = sheets[spread.indexOf(n)]
  if (!own) throw new Error(`page ${n} is not in ${spread.join()}`)
  const { x: left, width, height, bleed } = own
  const view = fitView(sheets, canvas.width, canvas.height)

  const x = Math.round(canvas.x + view.x + (left - bleed) * view.zoom)
  const y = Math.round(canvas.y + view.y - bleed * view.zoom)
  const w = Math.round((width + 2 * bleed) * view.zoom)
  const h = Math.round((height + 2 * bleed) * view.zoom)
  await drawn(page)
  const shot = PNG.sync.read(await page.screenshot({ clip: { x, y, width: w, height: h }, style: '.status { display: none }' }))

  const raster = join(dir, 'satz.png')
  execFileSync('mutool', ['draw', '-q', '-M', '0', '-b', 'BleedBox', '-r', `${view.zoom * 72}`, '-o', raster, pdf, String(n)])
  const ref = PNG.sync.read(readFileSync(raster))
  expect(Math.abs(ref.width - w)).toBeLessThanOrEqual(1)
  expect(Math.abs(ref.height - h)).toBeLessThanOrEqual(1)
  const cw = Math.min(w, ref.width)
  const ch = Math.min(h, ref.height)

  const edge = (v: number, a: number, b: number) => Math.abs(v - a) <= EDGE || Math.abs(v - b) <= EDGE
  const t = bleed * view.zoom
  const sample = (img: PNG, px: number, py: number, c: number, pasteboard: boolean) => {
    let sum = 0
    for (let dy = 0; dy < BLOCK; dy++) {
      for (let dx = 0; dx < BLOCK; dx++) {
        const i = ((py + dy) * img.width + px + dx) * 4 + c
        const v = img.data.readUInt8(i)
        sum += pasteboard && v === BACKGROUND[c] ? 255 : v
      }
    }
    return sum / (BLOCK * BLOCK)
  }
  let compared = 0
  let differing = 0
  for (let py = 0; py + BLOCK <= ch; py += BLOCK) {
    for (let px = 0; px + BLOCK <= cw; px += BLOCK) {
      const cx = px + BLOCK / 2
      const cy = py + BLOCK / 2
      if (edge(cx, 0, w - 1) || edge(cy, 0, h - 1) || edge(cx, t, w - 1 - t) || edge(cy, t, h - 1 - t)) continue
      const inBleed = cx < t || cy < t || cx > w - 1 - t || cy > h - 1 - t
      const d = Math.max(...[0, 1, 2].map((c) => Math.abs(sample(shot, px, py, c, inBleed) - sample(ref, px, py, c, false))))
      compared++
      if (d > MAX_DIFF) differing++
    }
  }
  expect(differing / compared).toBeLessThan(maxShare)
  return pdf
}
