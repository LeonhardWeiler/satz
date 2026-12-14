import { readFileSync } from 'node:fs'
import { expect, test, vi } from 'vite-plus/test'
import { Engine, initSync } from './engine/engine'
import type { Snapshot } from './model'
import { Renderer } from './renderer'

vi.mock('./shade', () => ({ inks: () => ({}) }))

initSync({ module: readFileSync(new URL('engine/engine_bg.wasm', import.meta.url)) })
Engine.sample().free()

const fills: unknown[] = []
const fake = (canvas: { width: number; height: number }): object => {
  const state: Record<string | symbol, unknown> = {
    canvas,
    getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }),
    createLinearGradient: () => ({ addColorStop: () => {} }),
    createRadialGradient: () => ({ addColorStop: () => {} }),
    fillRect: () => fills.push(state.fillStyle),
  }
  return new Proxy(state, { get: (t, k) => (k in t ? t[k] : () => {}) })
}
const bitmaps: { closed: boolean }[] = []
Object.assign(globalThis, {
  createImageBitmap: () => {
    const b = { closed: false, close: () => (b.closed = true) }
    bitmaps.push(b)
    return Promise.resolve(b)
  },
  Path2D: function () {
    return new Proxy({}, { get: () => () => {} })
  },
  OffscreenCanvas: class {
    width: number
    height: number
    constructor(width: number, height: number) {
      ;[this.width, this.height] = [width, height]
    }
    getContext() {
      return fake(this)
    }
  },
})
const ctx = fake({ width: 300, height: 400 }) as CanvasRenderingContext2D

const firstPage = (engine: Engine) => {
  const [page] = (JSON.parse(engine.snapshot()) as Snapshot).pages
  if (!page) throw new Error('no page')
  return page
}

test('each glyph outline is fetched once for text in any size', () => {
  const engine = Engine.sample()
  const fetched: string[] = []
  const glyph = engine.glyph.bind(engine)
  engine.glyph = (font, g) => (fetched.push(`${font}/${g}`), glyph(font, g))
  const renderer = new Renderer(engine, () => {})
  const text = firstPage(engine).children.find((n) => n.kind === 'text')!
  for (const size of [12, 24, 12]) {
    engine.apply({ type: 'format', id: text.id, range: null, size })
    const page = firstPage(engine)
    renderer.draw(ctx, [page], [page], { x: 0, y: 0, zoom: 0.5 }, 1, null)
  }
  expect(fetched.length).toBeGreaterThan(0)
  expect(new Set(fetched).size).toBe(fetched.length)
})

test('text in a missing font is highlighted pink', () => {
  const engine = Engine.sample()
  const renderer = new Renderer(engine, () => {})
  const text = firstPage(engine).children.find((n) => n.kind === 'text')!
  const pink = () => {
    fills.length = 0
    const page = firstPage(engine)
    renderer.draw(ctx, [page], [page], { x: 0, y: 0, zoom: 0.5 }, 1, null)
    return fills.filter((f) => f === 'rgb(255 64 160 / 0.6)').length
  }
  expect(pink()).toBe(0)
  engine.apply({ type: 'format', id: text.id, range: null, font: { name: 'Gone Sans', family: '', style: '', hash: '0123456789abcdef' } })
  expect(pink()).toBeGreaterThan(0)
})

test('a sweep drops the display lists of pages not drawn since the last sweep', () => {
  const engine = Engine.sample()
  const page = firstPage(engine)
  let decoded = 0
  const displayList = engine.displayList.bind(engine)
  engine.displayList = (id) => (decoded++, displayList(id))
  const renderer = new Renderer(engine, () => {})
  const draw = (lists: (typeof page)[]) => {
    decoded = 0
    renderer.draw(ctx, lists, [page], { x: 0, y: 0, zoom: 0.5 }, 1, null)
    renderer.sweep()
    return decoded
  }
  expect(draw([page])).toBe(1)
  expect(draw([page])).toBe(0)
  draw([])
  expect(draw([page])).toBe(1)
})

test('the cmyk proof of the last drawn view is kept and stops decoding once it is done', async () => {
  const engine = Engine.sample()
  const page = firstPage(engine)
  let loaded = 0
  let done = () => {}
  const proof = new Promise<void>((r) => (done = r))
  const renderer = new Renderer(engine, () => (loaded++, done()))
  const draw = (x: number) => renderer.draw(ctx, [page], [page], { x, y: 0, zoom: 0.5 }, 1, null, true)
  draw(0)
  draw(10)
  expect(renderer.decoding).toBe(2)
  await proof
  expect(renderer.decoding).toBe(0)
  expect(loaded).toBe(1)
  expect(bitmaps.filter((b) => !b.closed)).toHaveLength(1)
  draw(10)
  expect(renderer.decoding).toBe(0)
})
