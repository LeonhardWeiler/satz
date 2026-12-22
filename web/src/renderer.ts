import type { Engine } from './engine/engine'
import { close, decode, type Op, type Paint as Fill } from './displayList'
import type { Grid, Guides } from './model'
import { adjust, inks, shades } from './shade'
import { gridSpans } from './snap'
import { toPath, type At, type Contour } from './vector'

export const MISSING = 2 ** 31
const [PLATE_CMY, PLATE_K] = [2 ** 30, 2 ** 29]

type Ctx = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D

export type View = { x: number; y: number; zoom: number }
export type Box = { x: number; y: number; w: number; h: number; rotation?: number }
type Line = [{ x: number; y: number }, { x: number; y: number }]
export type Overlay = {
  accent: string
  bad: string
  pasteboard?: boolean | undefined
  selection: (Box | Line)[]
  editing?: boolean | undefined
  hover?: Box | Line | undefined
  marquee?: Box | undefined
  handles?: Box | undefined
  radii?: { x: number; y: number }[] | undefined
  gaps?: { x: number; y: number; axis: 'x' | 'y' }[] | undefined
  ends?: Line | undefined
  insert?: [{ x: number; y: number }, { x: number; y: number }] | undefined
  pen?: { anchors: { x: number; y: number; hx: number; hy: number }[]; cursor?: { x: number; y: number } | undefined } | null | undefined
  text?: { ops: Uint32Array; x: number }[] | undefined
  found?: { ops: Uint32Array; x: number }[] | undefined
  ports?: readonly { x: number; y: number; state: 'threaded' | 'overset' | 'open' }[] | undefined
  vector?: { contours: Contour[]; at: At[]; hover?: At | undefined } | undefined
  crop?: { frame: Box; image: Box } | undefined
  grids?: boolean | undefined
  guide?: { x: number } | { y: number } | undefined
  threads?: [{ x: number; y: number }, { x: number; y: number }][] | undefined
}

const FIT_PADDING = 64
const IMAGE_BYTES = 256 * 2 ** 20
export const HANDLE = 8
const PORT = 10
const [MOVE, LINE, CUBIC, CLOSE] = [0, 1, 4, 5]

export type Sheet = { x: number; width: number; height: number; bleed: number; grids?: Grid[] | undefined; guides?: Guides }
export type Inked = { width: number; height: number; image: Uint8Array; rect: Box }

export function fitView(sheets: Sheet[], width: number, height: number): View {
  const left = Math.min(...sheets.map((s) => s.x))
  const w = Math.max(...sheets.map((s) => s.x + s.width)) - left
  const h = Math.max(...sheets.map((s) => s.height))
  const bleed = Math.max(...sheets.map((s) => s.bleed))
  const pad = Math.min(FIT_PADDING, width / 12, height / 12)
  const zoom = Math.min((width - 2 * pad) / (w + 2 * bleed), (height - 2 * pad) / (h + 2 * bleed))
  return { x: (width - w * zoom) / 2 - left * zoom, y: (height - h * zoom) / 2, zoom }
}

const BLEED = 'rgb(56 174 224 / 0.7)'
const CROP = 'rgb(128 131 139)'
const GRID = (alpha: number) => `rgb(255 72 72 / ${alpha})`
const GUIDE = 'rgb(0 170 255 / 0.9)'
const FAR = 1e5
const BLENDS = ['source-over', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'color-dodge', 'color-burn', 'hard-light', 'soft-light', 'difference', 'exclusion', 'hue', 'saturation', 'color', 'luminosity'] as const
const CAPS = ['butt', 'round', 'square'] as const
const JOINS = ['miter', 'round', 'bevel'] as const
const IDENTITY = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }

const css = (c: ArrayLike<number>) => `rgb(${(c[0] ?? 0) * 255} ${(c[1] ?? 0) * 255} ${(c[2] ?? 0) * 255} / ${c[3] ?? 1})`

function path2d(cmds: ArrayLike<number>, into = new Path2D()) {
  const at = (i: number) => cmds[i] ?? 0
  for (let i = 0; i < cmds.length;) {
    const v = at(i++)
    if (v === MOVE) into.moveTo(at(i++), at(i++))
    else if (v === LINE) into.lineTo(at(i++), at(i++))
    else if (v === CUBIC) into.bezierCurveTo(at(i++), at(i++), at(i++), at(i++), at(i++), at(i++))
    else if (v === CLOSE) into.closePath()
    else break
  }
  return into
}

function stroke(c: Ctx, x0: number, y0: number, x1: number, y1: number) {
  c.beginPath()
  c.moveTo(x0, y0)
  c.lineTo(x1, y1)
  c.stroke()
}

type Run = Extract<Op, { op: 'glyphRun' }>
type Stroke = Extract<Op, { op: 'strokePath' }>
type List = { id: string; x: number; inks?: Inked | undefined }
type Page = { id: string; x: number }
export type Source = Pick<Engine, 'listVersion' | 'plate' | 'displayList' | 'unite' | 'imageSource' | 'image' | 'extent' | 'glyph' | 'separation' | 'lut'>
export type Job = { key: string; pages: string; width: number; height: number; view: View; dpr: number; on: number; lists: Page[]; sheets: Sheet[]; clip: boolean }
export type Post = { job: Job; versions: [string, number][]; plates: [string, Uint32Array, Uint32Array][]; bleed: Float32Array; profile?: [string, Uint8Array, Uint8Array] | undefined }
export type Want = { glyphs: [number, number][]; extents: [number, number][]; images: number[] }
export type Answer = { glyphs: [number, number, Float32Array][]; extents: [number, number, Float32Array][]; images: [number, Float64Array, Uint8Array][] }
export type Reply = { want: Want } | { bitmap?: ImageBitmap }

const place = (c: Ctx, view: View, dpr: number) => {
  c.save()
  c.scale(dpr, dpr)
  c.translate(view.x, view.y)
  c.scale(view.zoom, view.zoom)
}

export class Renderer {
  private lists = new Map<string, { version: number; ops: Op[] }>()
  private drawn = new Set<string>()
  private paths = new WeakMap<Float32Array, Path2D>()
  private runs = new WeakMap<Run, { path: Path2D; missing?: [number, number, number, number] }>()
  private styles = new WeakMap<Fill, string | CanvasGradient>()
  private glyphs = new Map<string, Path2D>()
  private images = new Map<number, ImageBitmap | null>()
  private adjusted = new Map<number, { from: ImageBitmap; out: ImageBitmap }>()
  private decodes = 0
  private sources = new Map<number, Float64Array>()
  private inks = new Map<Uint8Array, OffscreenCanvas>()
  private shown = new Set<number>()
  private recorded = false
  private scene: OffscreenCanvas[] = []
  private sceneKey: unknown[] = []
  private plates: OffscreenCanvas[] = []
  private proofs = new Map<string, Job & { bitmap: ImageBitmap }>()
  private pending = new Map<string, Job>()
  private inflight: Job | undefined
  private worker: Worker | undefined
  private broken = false
  private sent = new Map<string, number>()
  private sentProfile: string | undefined
  private layers: OffscreenCanvas[] = []
  private depth = 0
  private lut: Uint8Array | undefined
  private separation: Uint8Array | undefined
  private profile = ''
  private bleed?: { key: string; cmds: Float32Array; path: Path2D }

  private engine: Source
  private loaded: () => void
  private maxImage: number
  failed = () => {}

  constructor(engine: Source, loaded: () => void, maxImage = Infinity) {
    this.engine = engine
    this.loaded = loaded
    this.maxImage = maxImage
  }

  get decoding() {
    return this.decodes + this.pending.size
  }

  draw(c: Ctx, lists: List[], sheets: Sheet[], view: View, dpr: number, overlay: Overlay | null, cmyk = false, on = 15) {
    cmyk &&= !this.broken && shades()
    c.setTransform(IDENTITY)
    c.clearRect(0, 0, c.canvas.width, c.canvas.height)
    const sheet = sheets.map((s) => [s.x, s.width, s.height, s.bleed]).join()
    const clip = !overlay?.pasteboard
    const pages = lists.map((l) => l.id).join()
    const proof = [c.canvas.width, c.canvas.height, dpr, view.x, view.y, view.zoom, on, clip, this.profile, sheet, ...lists.flatMap((l) => [l.id, l.x, this.engine.listVersion(l.id)])].join()
    const key = [proof, cmyk, ...lists.map((l) => l.inks?.image)]
    const bleed = this.bleedOf(sheets).path
    const content = (c: Ctx) => {
      const { width, height } = c.canvas
      if (cmyk) this.drawPlates(c, { key: proof, pages, width, height, view: { ...view }, dpr, on, lists: lists.map(({ id, x }) => ({ id, x })), sheets: sheets.map(({ x, width, height, bleed }) => ({ x, width, height, bleed })), clip })
      place(c, view, dpr)
      if (!cmyk) this.pages(c, lists, sheets, 0, clip)
      c.clip(bleed)
      c.imageSmoothingEnabled = false
      for (const { x, inks } of lists) {
        if (!inks) continue
        const { x: l, y: t, w, h } = inks.rect
        c.drawImage(this.inkImage(inks), x + l, t, w, h)
      }
      c.imageSmoothingEnabled = true
      c.restore()
    }
    if (overlay) this.drawScene(c, key, content)
    else content(c)
    for (const pixels of this.inks.keys()) if (!lists.some((l) => l.inks?.image === pixels)) this.inks.delete(pixels)
    place(c, view, dpr)
    const line = (x0: number, y0: number, x1: number, y1: number) => stroke(c, x0, y0, x1, y1)
    if (overlay?.grids) {
      c.lineWidth = 1 / view.zoom
      for (const s of sheets) {
        const { x, y } = gridSpans(s)
        for (const [spans, across] of [
          [x, s.height],
          [y, s.width],
        ] as const) {
          for (const [a, b, m = 0] of spans) {
            const [rx, ry, rw, rh] = spans === x ? [a, m, b - a, across - 2 * m] : [s.x + m, a, across - 2 * m, b - a]
            if (a === b) {
              c.strokeStyle = GRID(0.2)
              line(rx, ry, rx + rw, ry + rh)
            } else {
              c.fillStyle = GRID(0.06)
              c.fillRect(rx, ry, rw, rh)
            }
          }
        }
      }
      const guide = (g: { x: number } | { y: number }) => ('x' in g ? line(g.x, -FAR, g.x, FAR) : line(-FAR, g.y, FAR, g.y))
      c.strokeStyle = GUIDE
      for (const s of sheets) {
        for (const x of s.guides?.x ?? []) guide({ x: s.x + x })
        for (const y of s.guides?.y ?? []) guide({ y })
      }
      if (overlay.guide) {
        c.strokeStyle = overlay.accent
        c.lineWidth = 2 / view.zoom
        guide(overlay.guide)
      }
    }
    for (const { ops, x } of overlay?.found ?? []) {
      const list = decode(ops)
      this.layered(
        c,
        (l) => (l.translate(x, 0), this.drawOps(l, list, 0, list.length)),
        (c, layer) => ((c.globalAlpha = 0.4), c.drawImage(layer, 0, 0)),
      )
    }
    for (const { ops, x } of overlay?.text ?? []) {
      const list = decode(ops)
      c.save()
      c.translate(x, 0)
      this.drawOps(c, list, 0, list.length)
      c.restore()
    }
    c.lineWidth = 1 / view.zoom
    c.strokeStyle = BLEED
    c.setLineDash([4 / view.zoom, 3 / view.zoom])
    c.stroke(bleed)
    c.setLineDash([])
    c.strokeStyle = CROP
    for (const s of sheets) c.strokeRect(s.x, 0, s.width, s.height)
    const l = Math.min(...sheets.map((s) => s.x))
    const r = Math.max(...sheets.map((s) => s.x + s.width))
    const b = Math.max(...sheets.map((s) => s.height))
    const off = Math.max(...sheets.map((s) => s.bleed)) + 4 / view.zoom
    const len = 14 / view.zoom
    for (const [x, y, dx, dy] of [
      [l, 0, -1, -1],
      [r, 0, 1, -1],
      [l, b, -1, 1],
      [r, b, 1, 1],
    ] as const) {
      line(x + dx * off, y, x + dx * (off + len), y)
      line(x, y + dy * off, x, y + dy * (off + len))
    }
    c.restore()
    if (overlay) this.drawOverlay(c, view, dpr, overlay)
  }

  sweep() {
    if (!this.recorded) return
    this.recorded = false
    for (const id of this.shown) {
      const image = this.images.get(id)
      if (image === undefined) continue
      this.images.delete(id)
      this.images.set(id, image)
    }
    const size = (i: ImageBitmap | null) => (i ? i.width * i.height * 4 : 0)
    let bytes = 0
    for (const image of this.images.values()) bytes += size(image)
    for (const [id, image] of this.images) {
      if (bytes <= IMAGE_BYTES || this.shown.has(id)) break
      bytes -= size(image)
      image?.close()
      this.images.delete(id)
    }
    for (const [id, { out }] of this.adjusted) {
      if (this.shown.has(id)) continue
      out.close()
      this.adjusted.delete(id)
    }
    for (const id of this.sources.keys()) if (!this.shown.has(id)) this.sources.delete(id)
    for (const key of this.lists.keys()) if (!this.drawn.has(key)) this.lists.delete(key)
    for (const [pages, { bitmap }] of this.proofs) {
      if (this.drawn.has(`proof ${pages}`)) continue
      bitmap.close()
      this.proofs.delete(pages)
    }
    this.shown.clear()
    this.drawn.clear()
  }

  cached(id: number) {
    return this.images.has(id)
  }

  ops(id: string, plate: 0 | 1 | 2) {
    const version = this.engine.listVersion(id)
    const key = `${id} ${plate}`
    this.drawn.add(key)
    let list = this.lists.get(key)
    if (list?.version !== version) {
      list = { version, ops: decode(plate ? this.engine.plate(id, plate === 2) : this.engine.displayList(id)) }
      this.lists.set(key, list)
    }
    return list.ops
  }

  private bleedOf(sheets: Sheet[]) {
    const key = sheets.map((s) => [s.x, s.width, s.height, s.bleed]).join()
    if (this.bleed?.key !== key) {
      const boxes = sheets.flatMap((s) => {
        const [l, t, r, b] = [s.x - s.bleed, -s.bleed, s.x + s.width + s.bleed, s.height + s.bleed]
        return [MOVE, l, t, LINE, r, t, LINE, r, b, LINE, l, b, CLOSE]
      })
      const cmds = this.engine.unite(new Float32Array(boxes))
      this.bleed = { key, cmds, path: path2d(cmds) }
    }
    return this.bleed
  }

  private pages(c: Ctx, lists: Page[], sheets: Sheet[], plate: 0 | 1 | 2, clip: boolean) {
    this.recorded = true
    c.fillStyle = 'white'
    for (const s of sheets) c.fillRect(s.x, 0, s.width, s.height)
    c.save()
    if (clip) c.clip(this.bleedOf(sheets).path)
    for (const { id, x } of lists) {
      const ops = this.ops(id, plate)
      for (const op of ops) {
        if (op.op !== 'image') continue
        const id = this.source(op.image)[0] ?? op.image
        if (!this.images.has(id)) this.decode(id)
        this.shown.add(id).add(op.image)
      }
      c.save()
      c.translate(x, 0)
      this.drawOps(c, ops, ops[0]?.op === 'page' ? 1 : 0, ops.length)
      c.restore()
    }
    c.restore()
  }

  proof({ width, height, view, dpr, on, lists, sheets, clip }: Job) {
    const [cmy, k] = ([1, 2] as const).map((plate, i) => {
      const p = this.canvas(this.plates, i, width, height)
      place(p, view, dpr)
      this.pages(p, lists, sheets, plate, clip)
      return p.canvas
    })
    return inks(cmy!, k!, width, height, (this.lut ??= this.engine.lut()), on)
  }

  private source(id: number) {
    let s = this.sources.get(id)
    if (!s) this.sources.set(id, (s = this.engine.imageSource(id)))
    return s
  }

  private decode(id: number) {
    const { images } = this
    images.set(id, null)
    this.decodes++
    const done = (bitmap: ImageBitmap | null) => {
      this.decodes--
      if (images.get(id) !== null) return bitmap?.close()
      images.set(id, bitmap)
      this.sceneKey = []
      this.loaded()
    }
    createImageBitmap(new Blob([this.engine.image(id) as Uint8Array<ArrayBuffer>]), { imageOrientation: 'none', premultiplyAlpha: 'premultiply' })
      .then((full) => {
        const f = this.maxImage / Math.max(full.width, full.height)
        if (f >= 1) return full
        const [resizeWidth, resizeHeight] = [Math.ceil(full.width * f), Math.ceil(full.height * f)]
        return createImageBitmap(full, { resizeWidth, resizeHeight, resizeQuality: 'high', premultiplyAlpha: 'premultiply' }).finally(() => full.close())
      })
      .then(done, () => done(null))
  }

  private canvas(pool: OffscreenCanvas[], i: number, width: number, height: number) {
    let canvas = pool[i]
    if (!canvas) pool.push((canvas = new OffscreenCanvas(width, height)))
    if (canvas.width !== width || canvas.height !== height) [canvas.width, canvas.height] = [width, height]
    const c = canvas.getContext('2d')!
    c.reset()
    return c
  }

  private layered(c: Ctx, draw: (layer: Ctx) => void, composite: (c: Ctx, layer: OffscreenCanvas) => void) {
    const l = this.canvas(this.layers, this.depth++, c.canvas.width, c.canvas.height)
    l.setTransform(c.getTransform())
    draw(l)
    c.save()
    c.setTransform(IDENTITY)
    composite(c, l.canvas)
    c.restore()
    this.depth--
  }

  private drawScene(c: Ctx, key: unknown[], content: (c: Ctx) => void) {
    const { width, height } = c.canvas
    if (!width || !height) return
    if (this.sceneKey.length !== key.length || this.sceneKey.some((v, i) => v !== key[i])) {
      content(this.canvas(this.scene, 0, width, height))
      this.sceneKey = key
    }
    c.save()
    c.setTransform(IDENTITY)
    c.drawImage(this.scene[0]!, 0, 0)
    c.restore()
  }

  private drawPlates(c: Ctx, job: Job) {
    if (!job.width || !job.height) return
    this.recorded = true
    this.drawn.add(`proof ${job.pages}`)
    const p = this.proofs.get(job.pages)
    if (p?.key !== job.key && this.pending.get(job.pages)?.key !== job.key) {
      this.pending.set(job.pages, job)
      this.send()
    }
    if (!p) return
    const s = (job.dpr * job.view.zoom) / (p.dpr * p.view.zoom)
    c.save()
    c.setTransform(s, 0, 0, s, job.dpr * job.view.x - s * p.dpr * p.view.x, job.dpr * job.view.y - s * p.dpr * p.view.y)
    c.drawImage(p.bitmap, 0, 0)
    c.restore()
  }

  private send() {
    const [job] = this.pending.values()
    if (this.inflight || !job) return
    this.inflight = job
    const e = this.engine
    if (!this.worker) {
      this.worker = new Worker(new URL('./proofWorker.ts', import.meta.url), { type: 'module' })
      this.worker.onmessage = ({ data }: MessageEvent<Reply>) => ('want' in data ? this.answer(data.want) : this.received(data.bitmap))
      this.worker.onerror = () => {
        this.worker?.terminate()
        this.broken = true
        this.inflight = undefined
        this.pending.clear()
        this.failed()
        this.loaded()
      }
    }
    const versions = job.lists.map(({ id }): [string, number] => [id, e.listVersion(id)])
    const plates = versions.filter(([id, v]) => this.sent.get(id) !== v).map(([id, v]): [string, Uint32Array, Uint32Array] => (this.sent.set(id, v), [id, e.plate(id, false), e.plate(id, true)]))
    const profile = this.sentProfile === this.profile ? undefined : ((this.sentProfile = this.profile), [this.profile, e.lut(), e.separation()] as [string, Uint8Array, Uint8Array])
    this.worker.postMessage(
      { job, versions, plates, bleed: this.bleedOf(job.sheets).cmds, profile } satisfies Post,
      plates.flatMap(([, cmy, k]) => [cmy.buffer, k.buffer]),
    )
  }

  private answer({ glyphs, extents, images }: Want) {
    const e = this.engine
    const files = images.map((op): [number, Float64Array, Uint8Array] => {
      const s = e.imageSource(op)
      return [op, s, e.image(s[0] ?? op)]
    })
    const answer: Answer = { glyphs: glyphs.map(([f, g]) => [f, g, e.glyph(f, g)]), extents: extents.map(([f, g]) => [f, g, e.extent(f, g)]), images: files }
    this.worker?.postMessage(
      answer,
      files.map(([, , b]) => b.buffer),
    )
  }

  private received(bitmap: ImageBitmap | undefined) {
    const job = this.inflight!
    this.inflight = undefined
    if (this.pending.get(job.pages)?.key === job.key) this.pending.delete(job.pages)
    if (bitmap) {
      this.proofs.get(job.pages)?.bitmap.close()
      this.proofs.set(job.pages, { ...job, bitmap })
      this.sceneKey = []
    }
    this.send()
    if (bitmap) this.loaded()
  }

  private drawOverlay(c: Ctx, view: View, dpr: number, { accent, bad, selection, editing, hover, marquee, handles, radii, gaps, ends, pen, insert, ports, threads, vector, crop }: Overlay) {
    const screen = (b: Box) => [Math.round(view.x + b.x * view.zoom) + 0.5, Math.round(view.y + b.y * view.zoom) + 0.5, Math.round(b.w * view.zoom), Math.round(b.h * view.zoom)] as const
    const at = (x: number, y: number) => [view.x + x * view.zoom, view.y + y * view.zoom] as const
    const line = (x0: number, y0: number, x1: number, y1: number) => stroke(c, x0, y0, x1, y1)
    const width = (w: number, draw: () => void) => {
      c.lineWidth = w
      draw()
      c.lineWidth = 1
    }
    const framed = (fill: string, shape: () => void) => {
      c.beginPath()
      shape()
      c.fillStyle = fill
      c.fill()
      c.stroke()
    }
    const square = (x: number, y: number, size: number) => framed('white', () => c.rect(Math.floor(x - size / 2) + 0.5, Math.floor(y - size / 2) + 0.5, size, size))
    const turned = (b: Box, draw: () => void) => {
      c.save()
      if (b.rotation) {
        const [x, y] = at(b.x + b.w / 2, b.y + b.h / 2)
        c.translate(x, y)
        c.rotate((-b.rotation * Math.PI) / 180)
        c.translate(-x, -y)
      }
      draw()
      c.restore()
    }
    c.save()
    c.scale(dpr, dpr)
    c.strokeStyle = accent
    c.lineWidth = 1
    const outline = (b: Box | Line) => (Array.isArray(b) ? line(...at(b[0].x, b[0].y), ...at(b[1].x, b[1].y)) : turned(b, () => c.strokeRect(...screen(b))))
    width(editing ? 2 : 1, () => selection.forEach(outline))
    if (hover) width(2, () => outline(hover))
    if (marquee) {
      const r = [marquee.x + 0.5, marquee.y + 0.5, marquee.w, marquee.h] as const
      c.globalAlpha = 0.08
      c.fillStyle = accent
      c.fillRect(...r)
      c.globalAlpha = 1
      c.strokeRect(...r)
    }
    const last = pen?.anchors.at(-1)
    if (pen && last) {
      if (pen.cursor) line(...at(last.x, last.y), ...at(pen.cursor.x, pen.cursor.y))
      if (last.hx || last.hy) line(...at(last.x - last.hx, last.y - last.hy), ...at(last.x + last.hx, last.y + last.hy))
      for (const a of pen.anchors) square(...at(a.x, a.y), 7)
    }
    if (vector) {
      const screen = vector.contours.map((ct) => ({
        ...ct,
        knots: ct.knots.map((k) => {
          const [[x, y], [ix, iy], [ox, oy]] = [at(k.x, k.y), at(k.ix, k.iy), at(k.ox, k.oy)]
          return { x, y, ix, iy, ox, oy }
        }),
      }))
      c.stroke(path2d(toPath(screen)))
      screen.forEach(({ knots }, ci) =>
        knots.forEach((k, i) => {
          const picked = vector.at.some((a) => a[0] === ci && a[1] === i)
          if (picked) {
            for (const [x, y] of [
              [k.ix, k.iy],
              [k.ox, k.oy],
            ] as const) {
              if (x === k.x && y === k.y) continue
              line(k.x, k.y, x, y)
              c.beginPath()
              c.arc(x, y, 3, 0, 2 * Math.PI)
              c.stroke()
            }
          }
          const over = vector.hover?.[0] === ci && vector.hover[1] === i
          square(k.x, k.y, over ? 9 : 7)
          if (picked || over) {
            c.fillStyle = accent
            c.fillRect(Math.floor(k.x - 3.5) + 0.5, Math.floor(k.y - 3.5) + 0.5, 7, 7)
          }
        }),
      )
    }
    if (ends) {
      const [a, b] = ends
      line(...at(a.x, a.y), ...at(b.x, b.y))
      for (const e of ends) square(...at(e.x, e.y), HANDLE)
    }
    if (insert) width(2, () => line(...at(insert[0].x, insert[0].y), ...at(insert[1].x, insert[1].y)))
    if (crop) {
      turned(crop.frame, () => {
        const dim = new Path2D()
        dim.rect(-FAR, -FAR, 2 * FAR, 2 * FAR)
        dim.rect(...screen(crop.frame))
        c.save()
        c.clip(dim, 'evenodd')
        c.fillStyle = 'rgb(0 0 0 / 0.35)'
        c.fillRect(-FAR, -FAR, 2 * FAR, 2 * FAR)
        c.restore()
        c.setLineDash([4, 3])
        c.strokeRect(...screen(crop.image))
        c.setLineDash([])
      })
    }
    if (handles) {
      turned(handles, () => {
        const [x, y, w, h] = screen(handles)
        c.strokeRect(x, y, w, h)
        for (const sx of [x, x + w]) for (const sy of [y, y + h]) square(sx, sy, HANDLE)
        if (h > 4 * HANDLE) for (const sx of [x, x + w]) square(sx, y + h / 2, HANDLE)
        for (const p of radii ?? []) framed('white', () => c.arc(p.x, p.y, HANDLE / 2, 0, 2 * Math.PI))
      })
    }
    for (const g of gaps ?? []) {
      const [w, h] = g.axis === 'x' ? [4, 14] : [14, 4]
      framed('white', () => c.roundRect(Math.round(g.x - w / 2) + 0.5, Math.round(g.y - h / 2) + 0.5, w, h, 2))
    }
    for (const [a, b] of threads ?? []) line(a.x, a.y, b.x, b.y)
    for (const p of ports ?? []) {
      square(p.x, p.y, PORT)
      const [x, y] = [Math.floor(p.x) + 0.5, Math.floor(p.y) + 0.5]
      if (p.state === 'overset' || p.state === 'open') {
        if (p.state === 'overset') c.strokeStyle = bad
        width(p.state === 'overset' ? 2 : 1.5, () => (line(x - 3, y, x + 3, y), line(x, y - 3, x, y + 3)))
        c.strokeStyle = accent
      } else {
        c.beginPath()
        c.moveTo(x - 2, y - 3)
        c.lineTo(x + 3, y)
        c.lineTo(x - 2, y + 3)
        c.closePath()
        c.fillStyle = accent
        c.fill()
      }
    }
    c.restore()
  }

  private drawOps(c: Ctx, ops: Op[], from: number, to: number) {
    for (let i = from; i < to; i++) {
      const op = ops[i]
      if (!op) break
      if (op.op === 'pushClip') {
        const end = close(ops, i)
        c.save()
        c.clip(this.clip(op), op.invert ? 'evenodd' : 'nonzero')
        this.drawOps(c, ops, i + 1, end)
        c.restore()
        i = end
      } else if (op.op === 'pushTransform') {
        const end = close(ops, i)
        c.save()
        c.transform(...op.transform)
        this.drawOps(c, ops, i + 1, end)
        c.restore()
        i = end
      } else if (op.op === 'pushLayer') {
        const end = close(ops, i)
        if (op.opacity >= 1 && !op.blend && op.blur <= 0 && !op.shadows.length) this.drawOps(c, ops, i + 1, end)
        else this.drawLayer(c, op, (l) => this.drawOps(l, ops, i + 1, end))
        i = end
      } else if (op.op === 'beginMask') {
        const mid = close(ops, i)
        const end = close(ops, mid)
        this.layered(
          c,
          (l) => {
            this.drawOps(l, ops, mid + 1, end)
            this.layered(
              l,
              (m) => this.drawOps(m, ops, i + 1, mid),
              (l, mask) => ((l.globalCompositeOperation = 'destination-in'), l.drawImage(mask, 0, 0)),
            )
          },
          (c, layer) => c.drawImage(layer, 0, 0),
        )
        i = end
      } else this.drawOp(c, op)
    }
  }

  private drawLayer(c: Ctx, op: Extract<Op, { op: 'pushLayer' }>, content: (l: Ctx) => void) {
    const m = c.getTransform()
    const scale = Math.sqrt(Math.abs(m.a * m.d - m.b * m.c))
    const blur = op.blur > 0 ? `blur(${op.blur * scale}px)` : 'none'
    const finish = (c: Ctx, layer: OffscreenCanvas) => {
      c.globalAlpha = op.opacity
      c.globalCompositeOperation = BLENDS[op.blend] ?? 'source-over'
      c.drawImage(layer, 0, 0)
    }
    if (!op.shadows.length) {
      return this.layered(c, content, (c, layer) => {
        c.filter = blur
        finish(c, layer)
      })
    }
    this.layered(
      c,
      (g) =>
        this.layered(g, content, (g, layer) => {
          for (const s of op.shadows) {
            const [dx, dy] = [m.a * s.offset[0] + m.c * s.offset[1], m.b * s.offset[0] + m.d * s.offset[1]]
            this.layered(
              g,
              (t) => {
                t.setTransform(IDENTITY)
                t.drawImage(layer, 0, 0)
                t.globalCompositeOperation = 'source-in'
                t.fillStyle = css(s.color)
                t.fillRect(0, 0, t.canvas.width, t.canvas.height)
              },
              (g, shadow) => {
                g.filter = s.blur > 0 ? `blur(${s.blur * scale}px)` : 'none'
                g.drawImage(shadow, dx, dy)
              },
            )
          }
          g.filter = blur
          g.drawImage(layer, 0, 0)
        }),
      finish,
    )
  }

  private path(cmds: Float32Array) {
    let p = this.paths.get(cmds)
    if (!p) this.paths.set(cmds, (p = path2d(cmds)))
    return p
  }

  private clip(op: Extract<Op, { op: 'pushClip' }>) {
    if (!op.invert) return this.path(op.path)
    let p = this.paths.get(op.path)
    if (!p) {
      p = new Path2D()
      p.rect(-FAR, -FAR, 2 * FAR, 2 * FAR)
      this.paths.set(op.path, path2d(op.path, p))
    }
    return p
  }

  private run(op: Run) {
    let run = this.runs.get(op)
    if (!run) {
      const path = new Path2D()
      const { font, size, glyphs, positions } = op
      glyphs.forEach((g, i) => path.addPath(this.glyph(font, g), { a: size, d: size, e: positions[2 * i] ?? 0, f: positions[2 * i + 1] ?? 0 }))
      run = { path }
      const last = glyphs.at(-1)
      if (font >= MISSING && last !== undefined) {
        const [ascent = 0, descent = 0, advance = 0] = this.engine.extent(font, last)
        const [x = 0, y = 0] = positions
        run.missing = [x, y + ascent * size, (positions.at(-2) ?? x) + advance * size - x, (descent - ascent) * size]
      }
      this.runs.set(op, run)
    }
    return run
  }

  private glyph(font: number, glyph: number) {
    const key = `${font}/${glyph}`
    let p = this.glyphs.get(key)
    if (!p) this.glyphs.set(key, (p = path2d(this.engine.glyph(font, glyph))))
    return p
  }

  private style(c: Ctx, p: Fill) {
    let s = this.styles.get(p)
    if (s === undefined) {
      if (p.type === 'solid') s = css(p.color)
      else if (p.stops.length < 2) s = p.stops[0] ? css(p.stops[0].color) : 'transparent'
      else {
        s = p.type === 'linear' ? c.createLinearGradient(0, 0, 1, 0) : c.createRadialGradient(0, 0, 0, 0, 0, 1)
        for (const { at, color } of p.stops) s.addColorStop(Math.min(1, Math.max(0, at)), css(color))
      }
      this.styles.set(p, s)
    }
    return s
  }

  private paint(c: Ctx, p: Fill, path: Path2D, stroke?: Stroke) {
    const style = this.style(c, p)
    const pen = (c: Ctx) => {
      if (!stroke) return
      c.lineWidth = stroke.width
      c.lineCap = CAPS[stroke.cap] ?? 'butt'
      c.lineJoin = JOINS[stroke.join] ?? 'miter'
      c.miterLimit = 4
    }
    if (typeof style === 'string') {
      pen(c)
      if (stroke) {
        c.strokeStyle = style
        c.stroke(path)
      } else {
        c.fillStyle = style
        c.fill(path)
      }
      return
    }
    const gradient = (c: Ctx) => {
      if (p.type !== 'solid') c.transform(...p.transform)
      c.fillStyle = style
      c.fillRect(-FAR, -FAR, 2 * FAR, 2 * FAR)
    }
    if (!stroke) {
      c.save()
      c.clip(path)
      gradient(c)
      c.restore()
      return
    }
    this.layered(
      c,
      (l) => {
        pen(l)
        l.stroke(path)
        l.globalCompositeOperation = 'source-in'
        gradient(l)
      },
      (c, layer) => c.drawImage(layer, 0, 0),
    )
  }

  private drawOp(c: Ctx, op: Op) {
    if (op.op === 'image') this.drawImage(c, op)
    else if (op.op === 'fillPath') this.paint(c, op.paint, this.path(op.path))
    else if (op.op === 'strokePath') this.paint(c, op.paint, this.path(op.path), op)
    else if (op.op === 'glyphRun') {
      const run = this.run(op)
      if (run.missing) {
        c.fillStyle = 'rgb(255 64 160 / 0.6)'
        c.fillRect(...run.missing)
      }
      this.paint(c, op.paint, run.path)
    }
  }

  private drawImage(c: Ctx, { image, transform }: Extract<Op, { op: 'image' }>) {
    const [id, ...values] = this.source(image)
    const src = this.images.get(id ?? image)
    if (!src) return
    let pic = src
    if (id !== undefined && shades()) {
      let a = this.adjusted.get(image)
      if (a?.from !== src) {
        a?.out.close()
        this.separation ??= this.engine.separation()
        a = { from: src, out: adjust(src, this.separation, values, image & PLATE_CMY ? 1 : image & PLATE_K ? 2 : 0) }
        this.adjusted.set(image, a)
      }
      pic = a.out
    }
    c.save()
    c.transform(...transform)
    c.imageSmoothingQuality = 'high'
    c.drawImage(pic, 0, 0, 1, 1)
    c.restore()
  }

  reprofile(name: string) {
    if (name === this.profile) return
    this.profile = name
    this.lut = this.separation = undefined
    for (const image of this.images.values()) image?.close()
    this.images.clear()
    for (const { out } of this.adjusted.values()) out.close()
    this.adjusted.clear()
    this.sceneKey = []
  }

  private inkImage({ width, height, image }: Inked) {
    let canvas = this.inks.get(image)
    if (!canvas) {
      canvas = new OffscreenCanvas(width, height)
      canvas.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(image.buffer as ArrayBuffer, image.byteOffset, image.length), width, height), 0, 0)
      this.inks.set(image, canvas)
    }
    return canvas
  }

  delete() {
    this.reprofile('\0')
    this.inks.clear()
    this.worker?.terminate()
    for (const { bitmap } of this.proofs.values()) bitmap.close()
    this.proofs.clear()
    this.pending.clear()
  }
}
