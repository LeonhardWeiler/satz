import init, { Engine, zip, type Inks } from './engine-io/engine_io'
import type { Snapshot } from './model'

export type Preview = { pages: string[]; ppi: number; on: number; limit: number; over: boolean; gamut: boolean }
export type Out = { pages: number[]; title: string } & ({ type: 'application/pdf' | 'application/zip' } | { type: 'image/png' | 'image/jpeg'; ppi: number })
export type Source = { bytes: Uint8Array; name: string }
export type Sheet = { page: string; width: number; height: number; image: Uint8Array; coverage: Float32Array }
export type Previewed = { ppi: number; sheets: Sheet[]; spots: string[]; max: number[]; highest: number }

const engine = init().then(() => new Engine())
type Page = { key: bigint; ppi: number; inks?: Inks | undefined; names: string[]; max: number[]; ink: number }
const pages = new Map<string, Page>()

function pageOf(e: Engine, id: string, ppi: number) {
  const key = e.printed(id)!
  const old = pages.get(id)
  if (old?.key === key && old.ppi === ppi) return old
  old?.inks?.free()
  const inks = e.inks(id, ppi)!
  const ink = inks.coverage().reduce((a, b) => Math.max(a, b), 0)
  const page: Page = { key, ppi, inks, names: ['C', 'M', 'Y', 'K', ...inks.spots()], max: [...inks.max()], ink }
  pages.set(id, page)
  return page
}

onmessage = async ({ data: { doc, fonts, images, preview, out, source } }: MessageEvent<{ doc: Uint8Array | null; fonts: Uint8Array[]; images: Uint8Array[]; preview?: Preview; out?: Out; source?: Source }>) => {
  try {
    const e = await engine
    for (const bytes of fonts) if (bytes.length) e.addFont(bytes)
    if (doc) e.sync(doc)
    for (const bytes of images) e.registerImage(bytes)
    const now = new Date()
    e.setToday(now.getFullYear(), now.getMonth() + 1, now.getDate())
    const date = now.toISOString().slice(0, 19) + 'Z'
    if (source) {
      const file = Engine.importFile(source.bytes, source.name)
      return postMessage({ file }, { transfer: [file.buffer] })
    }
    if (out && !('ppi' in out)) {
      const chosen = Uint32Array.from(out.pages)
      const file = out.type === 'application/pdf' ? e.pdf(out.title, date, chosen) : e.package(out.title, date, chosen)
      return postMessage({ file }, { transfer: [file.buffer] })
    }
    if (out) {
      const snap = JSON.parse(e.snapshot()) as Snapshot
      const files = await Promise.all(
        out.pages.map(async (i) => {
          const page = snap.pages[i]
          if (!page) throw new Error(`no page ${i + 1}`)
          const png = e.png(page.id, out.ppi)!
          if (out.type === 'image/png') return png
          const bitmap = await createImageBitmap(new Blob([png as Uint8Array<ArrayBuffer>]))
          const canvas = new OffscreenCanvas(bitmap.width, bitmap.height)
          canvas.getContext('2d')!.drawImage(bitmap, 0, 0)
          return new Uint8Array(await (await canvas.convertToBlob({ type: out.type, quality: 0.9 })).arrayBuffer())
        }),
      )
      const ext = out.type === 'image/png' ? 'png' : 'jpg'
      const [only, ...rest] = files
      const file =
        only && !rest.length
          ? only
          : zip(
              out.pages.map((i) => `${out.title}-${new Set(snap.labels).size === snap.labels.length ? snap.labels[i] : i + 1}.${ext}`),
              files,
              date,
            )
      return postMessage({ file }, { transfer: [file.buffer] })
    }
    const { pages: shown, ppi, on, limit, over, gamut } = preview!
    const snap = JSON.parse(e.snapshot()) as Snapshot
    const max = new Map<string, number>()
    let highest = 0
    for (const { id } of snap.pages) {
      const p = pageOf(e, id, ppi)
      p.names.forEach((name, k) => max.set(name, Math.max(p.max[k] ?? 0, max.get(name) ?? 0)))
      highest = Math.max(highest, p.ink)
    }
    for (const [id, p] of pages) {
      if (shown.includes(id)) continue
      p.inks?.free()
      p.inks = undefined
      if (!snap.pages.some((q) => q.id === id)) pages.delete(id)
    }
    const spots = [...max.keys()].slice(4)
    const sheets = shown.map((id): Sheet => {
      const p = pages.get(id)!
      const i = (p.inks ??= e.inks(id, ppi)!)
      const mask = [0, 1, 2, 3, ...p.names.slice(4).map((n) => 4 + spots.indexOf(n))].reduce((m, b, k) => (on & (1 << b) ? m | (1 << k) : m), 0)
      return { page: id, width: i.width, height: i.height, image: i.image(mask, limit, over, gamut), coverage: i.coverage() }
    })
    const result: Previewed = { ppi, sheets, spots, max: [...max.values()], highest }
    postMessage(result, { transfer: sheets.flatMap((s) => [s.image.buffer, s.coverage.buffer]) })
  } catch (e) {
    postMessage({ error: (e as Error).message })
  }
}
