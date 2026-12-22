import init, { importFile, inks, packageFile, pagePng, pdf, putFont, registerImage, retainImages, setProfile, zip, type Inks } from './engine-io/engine_io'
import type { Out, Preview, Previewed, Printed, Replies, Reply, Request, Sheet } from './exportProtocol'

const ready = init()
type Page = { key: bigint; job: Uint8Array; ppi: number; inks?: Inks | undefined; names: string[]; max: number[]; ink: number }
const pages = new Map<string, Page>()

function pageOf({ id, key, job }: Printed, ppi: number) {
  const old = pages.get(id)
  if (old?.key === key && old.ppi === ppi) return old
  old?.inks?.free()
  const bytes = job ?? old?.job
  if (!bytes) throw new Error(`no print of page ${id}`)
  const i = inks(bytes, ppi)!
  const ink = i.coverage().reduce((a, b) => Math.max(a, b), 0)
  const page: Page = { key, job: bytes, ppi, inks: i, names: ['C', 'M', 'Y', 'K', ...i.spots()], max: [...i.max()], ink }
  pages.set(id, page)
  return page
}

const send = <K extends keyof Replies>(_: K, reply: Replies[K], transfer: Transferable[]) => postMessage(reply satisfies Reply, { transfer })

async function exported(out: Out, jobs: Uint8Array[], names: string[], files: Uint8Array[], date: string): Promise<Uint8Array> {
  const [job] = jobs
  if (!('ppi' in out)) {
    if (!job) throw new Error('nothing to export')
    if (out.type === 'application/pdf') return pdf(job, out.title, date)
    const [list, ...data] = files
    return packageFile(job, out.title, date, JSON.parse(new TextDecoder().decode(list)) as string[], data)
  }
  const images = await Promise.all(
    jobs.map(async (j) => {
      const png = pagePng(j, out.ppi)!
      if (out.type === 'image/png') return png
      const bitmap = await createImageBitmap(new Blob([png as Uint8Array<ArrayBuffer>]))
      const canvas = new OffscreenCanvas(bitmap.width, bitmap.height)
      canvas.getContext('2d')!.drawImage(bitmap, 0, 0)
      return new Uint8Array(await (await canvas.convertToBlob({ type: out.type, quality: 0.9 })).arrayBuffer())
    }),
  )
  const [only, ...rest] = images
  return only && !rest.length ? only : zip(names, images, date)
}

function previewed({ pages: shown, ppi, on, limit, over, gamut }: Preview, printed: Printed[]): Previewed {
  const max = new Map<string, number>()
  let highest = 0
  for (const p of printed.map((p) => pageOf(p, ppi))) {
    p.names.forEach((name, k) => max.set(name, Math.max(p.max[k] ?? 0, max.get(name) ?? 0)))
    highest = Math.max(highest, p.ink)
  }
  for (const [id, p] of pages) {
    if (shown.includes(id)) continue
    p.inks?.free()
    p.inks = undefined
    if (!printed.some((q) => q.id === id)) pages.delete(id)
  }
  const spots = [...max.keys()].slice(4)
  const sheets = shown.map((id): Sheet => {
    const p = pages.get(id)!
    const i = (p.inks ??= inks(p.job, ppi)!)
    const mask = [0, 1, 2, 3, ...p.names.slice(4).map((n) => 4 + spots.indexOf(n))].reduce((m, b, k) => (on & (1 << b) ? m | (1 << k) : m), 0)
    return { page: id, width: i.width, height: i.height, image: i.image(mask, limit, over, gamut), coverage: i.coverage() }
  })
  return { ppi, sheets, spots, max: [...max.values()], highest }
}

onmessage = async ({ data }: MessageEvent<Request>) => {
  try {
    await ready
    for (const [id, bytes] of data.fonts) putFont(id, bytes)
    retainImages(data.keep)
    for (const bytes of data.images) registerImage(bytes)
    if (data.profile !== undefined) setProfile(data.profile ?? undefined)
    const date = new Date().toISOString().slice(0, 19) + 'Z'
    if (data.kind === 'source') {
      const [lost, ...parts] = importFile(data.source.bytes, data.source.name)
      return send(
        'source',
        { parts, lost: JSON.parse(new TextDecoder().decode(lost)) as string[] },
        parts.map((p) => p.buffer),
      )
    }
    if (data.kind === 'out') {
      const file = await exported(data.out, data.jobs, data.names, data.files, date)
      return send('out', { file }, [file.buffer])
    }
    const result = previewed(data.preview, data.printed)
    send(
      'preview',
      result,
      result.sheets.flatMap((s) => [s.image.buffer, s.coverage.buffer]),
    )
  } catch (e) {
    postMessage({ error: (e as Error).message } satisfies Reply)
  }
}
