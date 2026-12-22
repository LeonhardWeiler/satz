import { readFileSync } from 'node:fs'
import { expect, test } from 'vite-plus/test'
import { Engine, initSync } from './engine/engine'
import type { Snapshot } from './model'
import { Renderer } from './renderer'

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
const posts: { job: { pages: string; key: string }; plates: unknown[] }[] = []
let reply = (_: object) => {}
let fail = () => {}
Object.assign(globalThis, {
  Worker: class {
    onmessage = (_: { data: object }) => {}
    onerror = () => {}
    terminate() {}
    constructor() {
      fail = () => this.onerror()
      reply = (data) => this.onmessage({ data })
    }
    postMessage(m: (typeof posts)[number]) {
      posts.push(m)
    }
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

test('cmyk proofs go to the worker one at a time, only the newest per page set, until each set has its own', () => {
  const engine = Engine.sample()
  const page = firstPage(engine)
  const [a, b] = [[page], [page, { ...page, x: 600 }]]
  let loaded = 0
  const renderer = new Renderer(engine, () => loaded++)
  const draw = (lists: (typeof page)[], x: number) => renderer.draw(ctx, lists, [page], { x, y: 0, zoom: 0.5 }, 1, null, true)
  const bitmaps: { closed: boolean }[] = []
  const done = () => {
    const bitmap = { closed: false, close: () => (bitmap.closed = true) }
    bitmaps.push(bitmap)
    reply({ bitmap })
  }
  draw(a, 0)
  draw(a, 10)
  draw(b, 0)
  expect(posts).toHaveLength(1)
  expect(renderer.decoding).toBe(2)
  done()
  expect(posts.map((p) => p.plates.length)).toEqual([1, 0])
  done()
  expect(renderer.decoding).toBe(1)
  done()
  expect([renderer.decoding, loaded, posts.length]).toEqual([0, 3, 3])
  expect(bitmaps.map((b) => b.closed)).toEqual([true, false, false])
  draw(a, 10)
  draw(b, 0)
  expect(posts).toHaveLength(3)
})

test('a proof worker that fails says so once, and the page is drawn without print colors', () => {
  const engine = Engine.sample()
  const page = firstPage(engine)
  const calls: string[] = []
  const renderer = new Renderer(engine, () => calls.push('loaded'))
  renderer.failed = () => calls.push('failed')
  const draw = () => renderer.draw(ctx, [page], [page], { x: 0, y: 0, zoom: 0.5 }, 1, null, true)
  draw()
  const sent = posts.length
  fills.length = 0
  fail()
  expect(calls).toEqual(['failed', 'loaded'])
  expect(renderer.decoding).toBe(0)
  draw()
  expect([renderer.decoding, posts.length]).toEqual([0, sent])
  expect(fills.length).toBeGreaterThan(0)
})
