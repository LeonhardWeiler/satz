import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { type Page } from '@playwright/test'
import { PNG } from 'pngjs'
import { fitView } from '../src/renderer'
import { drawn, exportButton, expect } from './util'
const EDGE = 4
const DETAIL = 4
const AREA = 32
const BACKGROUND = [0x0a, 0x0a, 0x0a]
const MAX_DIFF = 48
const PLAIN = { share: 0.0005, area: 10 }
export const RICH = { share: 0.005, area: 30 }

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

export async function expectCanvasMatchesPdf(page: Page, n = 1, spread: readonly number[] = [n], pdf?: string, max = PLAIN) {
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

  const t = bleed * view.zoom
  const mean = (img: PNG, px: number, py: number, size: number, c: number, pasteboard: boolean) => {
    let sum = 0
    for (let dy = 0; dy < size; dy++) {
      for (let dx = 0; dx < size; dx++) {
        const v = img.data.readUInt8(((py + dy) * img.width + px + dx) * 4 + c)
        sum += pasteboard && v === BACKGROUND[c] ? 255 : v
      }
    }
    return sum / (size * size)
  }
  const differences = (size: number) => {
    const near = EDGE + (size - DETAIL) / 2
    const edge = (v: number, a: number, b: number) => Math.abs(v - a) <= near || Math.abs(v - b) <= near
    const all: number[] = []
    for (let py = 0; py + size <= ch; py += size) {
      for (let px = 0; px + size <= cw; px += size) {
        const cx = px + size / 2
        const cy = py + size / 2
        if (edge(cx, 0, w - 1) || edge(cy, 0, h - 1) || edge(cx, t, w - 1 - t) || edge(cy, t, h - 1 - t)) continue
        const inBleed = cx < t || cy < t || cx > w - 1 - t || cy > h - 1 - t
        all.push(Math.max(...[0, 1, 2].map((c) => Math.abs(mean(shot, px, py, size, c, inBleed) - mean(ref, px, py, size, c, false)))))
      }
    }
    return all
  }
  const detail = differences(DETAIL)
  expect(detail.filter((d) => d > MAX_DIFF).length / detail.length).toBeLessThan(max.share)
  expect(Math.max(...differences(AREA))).toBeLessThan(max.area)
  return pdf
}
