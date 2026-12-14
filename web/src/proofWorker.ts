import { MISSING, Renderer, type Answer, type Job, type Post, type Reply, type Source, type Want } from './renderer'

const versions = new Map<string, number>()
const plates = new Map<string, Uint32Array>()
const glyphs = new Map<string, Float32Array>()
const extents = new Map<string, Float32Array>()
const sources = new Map<number, Float64Array>()
const files = new Map<number, Uint8Array>()
let [lut, separation, bleed]: [Uint8Array, Uint8Array, Float32Array] = [new Uint8Array(), new Uint8Array(), new Float32Array()]

const source: Source = {
  listVersion: (id) => versions.get(id) ?? 0,
  plate: (id, k) => plates.get(`${id} ${k}`) ?? new Uint32Array(),
  displayList: () => new Uint32Array(),
  unite: () => bleed,
  glyph: (f, g) => glyphs.get(`${f}/${g}`) ?? new Float32Array(),
  extent: (f, g) => extents.get(`${f}/${g}`) ?? new Float32Array(),
  imageSource: (id) => sources.get(id) ?? new Float64Array(),
  image: (id) => {
    const bytes = files.get(id) ?? new Uint8Array()
    files.delete(id)
    return bytes
  },
  lut: () => lut,
  separation: () => separation,
}

let job: Job | undefined
const renderer = new Renderer(source, () => run())
const send = (reply: Reply, transfer: Transferable[] = []) => postMessage(reply, { transfer })

function wanted({ lists }: Job) {
  const want: Record<keyof Want, Map<string, number[]>> = { glyphs: new Map(), extents: new Map(), images: new Map() }
  for (const { id } of lists) {
    for (const op of [...renderer.ops(id, 1), ...renderer.ops(id, 2)]) {
      if (op.op === 'glyphRun') {
        for (const g of op.glyphs) if (!glyphs.has(`${op.font}/${g}`)) want.glyphs.set(`${op.font}/${g}`, [op.font, g])
        const last = op.glyphs.at(-1)
        if (op.font >= MISSING && last !== undefined && !extents.has(`${op.font}/${last}`)) want.extents.set(`${op.font}/${last}`, [op.font, last])
      } else if (op.op === 'image') {
        const s = sources.get(op.image)
        const file = s?.[0] ?? op.image
        if (!s || (!renderer.cached(file) && !files.has(file))) want.images.set(`${op.image}`, [op.image])
      }
    }
  }
  if (!want.glyphs.size && !want.extents.size && !want.images.size) return
  const pairs = (m: Map<string, number[]>) => [...m.values()] as [number, number][]
  return { glyphs: pairs(want.glyphs), extents: pairs(want.extents), images: [...want.images.values()].flat() }
}

function run() {
  if (!job) return
  try {
    const want = wanted(job)
    if (want) return send({ want })
    const canvas = renderer.proof(job)
    if (renderer.decoding) return
    job = undefined
    renderer.sweep()
    const bitmap = canvas.transferToImageBitmap()
    send({ bitmap }, [bitmap])
  } catch {
    job = undefined
    send({})
  }
}

onmessage = ({ data }: MessageEvent<Post | Answer>) => {
  if ('job' in data) {
    for (const [id, v] of data.versions) versions.set(id, v)
    for (const [id, cmy, k] of data.plates) plates.set(`${id} false`, cmy).set(`${id} true`, k)
    bleed = data.bleed
    if (data.profile) {
      ;[, lut, separation] = data.profile
      renderer.reprofile(data.profile[0])
    }
    job = data.job
  } else {
    for (const [f, g, path] of data.glyphs) glyphs.set(`${f}/${g}`, path)
    for (const [f, g, e] of data.extents) extents.set(`${f}/${g}`, e)
    for (const [op, s, bytes] of data.images) {
      sources.set(op, s)
      files.set(s[0] ?? op, bytes)
    }
  }
  run()
}
