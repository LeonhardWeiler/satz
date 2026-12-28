import { useSyncExternalStore } from 'react'
import { Engine, typeface } from './engine/engine'
import { firstPage, UNTITLED, type Editor } from './editor'
import type { Typeface } from './model'
import { PT_PER_IN, type Snapshot } from './types'
import type { Out, Preview, Replies, Reply, Request, Task } from './exportProtocol'
import { keys, resume, type Shared } from './live'

export type Handle = FileSystemFileHandle & {
  queryPermission(o: { mode: 'read' }): Promise<PermissionState>
  requestPermission(o: { mode: 'read' | 'readwrite' }): Promise<PermissionState>
  move?(name: string): Promise<void>
}
type Saved = { bytes: Uint8Array; name: string; handle: Handle | null; dirty: boolean }
export type Project = { id: string; name: string; at: number; thumb?: Uint8Array | undefined; live?: Shared | undefined }

type Types = { description: string; accept: Record<string, string[]> }[]
const TYPES = [{ description: 'Satz document', accept: { 'application/x-satz': ['.satz'] } }]
const OPENS = [{ description: 'Satz, SVG, PDF or Figma', accept: { 'application/x-satz': ['.satz'], 'image/svg+xml': ['.svg'], 'application/pdf': ['.pdf'], 'application/x-figma': ['.fig'] } }]
const IMAGE = { 'image/png': ['.png'], 'image/jpeg': ['.jpg', '.jpeg'] }
const IMAGES = [{ description: 'PNG or JPEG image', accept: IMAGE }]
const PLACES = [{ description: 'Image, SVG, PDF or Figma', accept: { ...IMAGE, 'image/svg+xml': ['.svg'], 'application/pdf': ['.pdf'], 'application/x-figma': ['.fig'] } }]
const imports = (name: string) => /\.(svg|pdf|fig)$/i.test(name)
const pickers = globalThis as {
  showSaveFilePicker?: (o: { suggestedName: string; types: Types }) => Promise<Handle>
  showOpenFilePicker?: (o: { types: Types; multiple?: boolean }) => Promise<[Handle, ...Handle[]]>
}

export function once<T>(load: () => Promise<T>) {
  let p: Promise<T> | undefined
  return () =>
    (p ??= load().catch((e: unknown) => {
      p = undefined
      throw e
    }))
}

export const upgrade = { waits: () => {}, wanted: () => {} }

const db = once(
  () =>
    new Promise<IDBDatabase>((done, fail) => {
      const r = indexedDB.open('satz', 4)
      r.onupgradeneeded = () => {
        for (const s of ['files', 'fonts', 'projects', 'links']) if (!r.result.objectStoreNames.contains(s)) r.result.createObjectStore(s)
      }
      r.onblocked = () => upgrade.waits()
      r.onsuccess = () => {
        r.result.onversionchange = async () => {
          await flush()
          r.result.close()
          upgrade.wanted()
        }
        done(r.result)
      }
      r.onerror = () => fail(r.error ?? new Error('the database did not open'))
    }),
)

async function store(name: 'files' | 'fonts' | 'projects' | 'links') {
  return (await db()).transaction(name, 'readwrite').objectStore(name)
}

const finished = (t: IDBTransaction) =>
  new Promise<void>((done, fail) => {
    t.oncomplete = () => done()
    t.onerror = t.onabort = () => fail(t.error ?? new Error('the write was aborted'))
  })

const result = <T>(r: IDBRequest) =>
  new Promise<T>((done, fail) => {
    r.onsuccess = () => done(r.result as T)
    r.onerror = () => fail(r.error ?? new Error('the request failed'))
  })

const updates = (id: string) => IDBKeyRange.bound([id, 0], [id, Infinity])

const stored = async (id: string) => {
  const files = await store('files')
  const [saved, after] = await Promise.all([result<Saved | undefined>(files.get(id)), result<Uint8Array[]>(files.getAll(updates(id)))])
  return saved && { ...saved, updates: after }
}

export async function projects() {
  const all = await result<Project[]>((await store('projects')).getAll())
  const old = !all.some((p) => p.id === 'doc') && (await stored('doc'))
  if (old) {
    const p = { id: 'doc', name: old.name, at: Date.now() }
    await result((await store('projects')).put(p, p.id))
    all.push(p)
  }
  return all.sort((a, b) => b.at - a.at)
}

export async function removeProject(editor: Editor, id: string) {
  const t = (await db()).transaction(['files', 'projects'], 'readwrite')
  t.objectStore('files').delete(id)
  t.objectStore('files').delete(updates(id))
  t.objectStore('projects').delete(id)
  await finished(t)
  if (editor.project === id) editor.set({ project: null })
}

const persist = once(() => navigator.storage.persist())
export const evictable = async () => !(await navigator.storage.persisted())

export const storedFonts = async () => result<Uint8Array[]>((await store('fonts')).getAll())

export let flush = () => Promise.resolve()

export function show(editor: Editor, id: string | null) {
  history.replaceState(null, '', id ? `#${id}` : location.pathname + location.search)
  editor.set(id ? { project: id, home: false } : { home: true })
}

export async function openProject(editor: Editor, id: string, secret?: string) {
  await flush()
  const saved = await stored(id).catch(() => undefined)
  if (!saved) return editor.fail('Could not open the project: it is not in this browser.')
  const kept = (await result<Project | undefined>((await store('projects')).get(id)))?.live
  const live = kept && { ...kept, secret: secret ?? kept.secret }
  const k = live && (await keys(live.secret))
  try {
    editor.load(saved.bytes, { name: saved.name, handle: saved.handle }, saved.dirty, saved.updates)
  } catch (e) {
    return editor.fail(`Could not open ${saved.name}: ${(e as Error).message}.`)
  }
  show(editor, id)
  if (live) resume(editor, live, k!)
  await findGranted(editor)
}

export async function takeOver(editor: Editor) {
  try {
    let id
    do {
      id = editor.project
      const saved = id && (await stored(id))
      if (saved && editor.project === id) editor.merge(saved.bytes, saved.updates, { name: saved.name, handle: saved.handle }, saved.dirty)
    } while (editor.project !== id)
    editor.set({ autosaves: true })
  } catch (e) {
    editor.fail(`Could not take over autosave: ${(e as Error).message}. Save the file with Ctrl+S.`)
  }
}

export async function begin(editor: Editor, bytes: Uint8Array, file = UNTITLED, updates: Uint8Array[] = []) {
  await flush()
  editor.load(bytes, file, false, updates)
  show(editor, crypto.randomUUID())
}

export const copyProject = (editor: Editor) => begin(editor, editor.engine.save(), { name: editor.file.name.replace(/(\.satz)?$/, ' copy.satz'), handle: null })

export function cover(engine: Editor['engine'], snapshot: Snapshot) {
  const p = firstPage(snapshot)
  return engine.png(p.id, (240 * PT_PER_IN) / Math.max(p.width, p.height))
}

export function autosave(editor: Editor) {
  const file = () => `${editor.project} ${editor.dirty} ${editor.file.name} ${editor.live?.edit ?? editor.live?.view}`
  const state = () => editor.engine.version() + file()
  let last = editor.live ? '' : state()
  let timer = 0
  let seen: Uint8Array | undefined
  let base = ''
  let appended = 0
  let thumb: { id: string; state: string; png: Uint8Array | undefined } | undefined
  const put = async (leaving = false) => {
    clearTimeout(timer)
    const now = state()
    const id = editor.project
    if (!editor.autosaves || !id) return
    const redraw = leaving && thumb?.id === id && thumb.state !== now
    if (now === last && !redraw) return
    const { name, handle } = editor.file
    try {
      if (thumb?.id !== id || redraw) thumb = { id, state: now, png: cover(editor.engine, editor.snapshot) }
      const png = thumb.png
      if (now === last) {
        await result((await store('projects')).put({ id, name, at: Date.now(), thumb: png, live: editor.live?.shared() } satisfies Project, id))
        return
      }
      const t = (await db()).transaction(['files', 'projects'], 'readwrite')
      const files = t.objectStore('files')
      const vv = editor.engine.versionVector()
      const live = editor.live?.shared()
      const whole = !seen || base !== file() || appended >= 100
      if (whole) {
        files.put({ bytes: editor.engine.updates(new Uint8Array()), name, handle, dirty: editor.dirty } satisfies Saved, id)
        files.delete(updates(id))
      } else files.put(editor.engine.updates(seen!), [id, appended + 1])
      t.objectStore('projects').put({ id, name, at: Date.now(), thumb: png, live } satisfies Project, id)
      t.commit()
      await finished(t)
      appended = whole ? 0 : appended + 1
      base = file()
      seen = vv
      last = now
      if (editor.autosaveFailed) editor.set({ autosaveFailed: false })
      void persist().catch(console.error)
    } catch (e) {
      if (!editor.autosaveFailed) {
        editor.fail(`Autosave failed: ${(e as Error).message}. Save the file with Ctrl+S.`)
        editor.set({ autosaveFailed: true })
      }
      clearTimeout(timer)
      timer = window.setTimeout(write, 10000)
    }
  }
  const write = () => void put()
  const leaveProject = () => void put(true)
  const later = () => {
    if (state() === last) return
    clearTimeout(timer)
    timer = window.setTimeout(write, 1000)
  }
  const hidden = () => document.visibilityState === 'hidden' && leaveProject()
  const leave = (e: BeforeUnloadEvent) => kept(editor) || e.preventDefault()
  const off = editor.subscribe(later)
  window.addEventListener('pagehide', leaveProject)
  window.addEventListener('beforeunload', leave)
  document.addEventListener('visibilitychange', hidden)
  flush = () => put(true)
  return () => {
    off()
    leaveProject()
    flush = () => Promise.resolve()
    window.removeEventListener('pagehide', leaveProject)
    window.removeEventListener('beforeunload', leave)
    document.removeEventListener('visibilitychange', hidden)
  }
}

export function download(bytes: Uint8Array, name: string, type: string) {
  const url = URL.createObjectURL(new Blob([bytes as Uint8Array<ArrayBuffer>], { type }))
  const a = document.createElement('a')
  a.href = url
  a.download = name
  a.click()
  URL.revokeObjectURL(url)
}

type Job = { worker?: Worker; stale: boolean; fonts: number; images: Set<string>; profile: string; printed: Map<string, bigint>; queue: Promise<unknown> }
const fresh = () => ({ stale: false, fonts: 0, images: new Set<string>(), profile: '', printed: new Map<string, bigint>() })
const exporter: Job = { ...fresh(), queue: Promise.resolve() }
const previewer: Job = { ...fresh(), queue: Promise.resolve() }

function reset(job: Job) {
  job.worker?.terminate()
  Object.assign(job, { worker: undefined, ...fresh() })
}

export async function removeFont(editor: Editor, hash: string) {
  editor.removeFont(hash)
  exporter.stale = previewer.stale = true
  await result((await store('fonts')).delete(hash))
}

function spawn(job: Job) {
  const w = new Worker(new URL('./exportWorker.ts', import.meta.url), { type: 'module' })
  w.onerror = () => reset(job)
  return w
}

export const warm = () => void (exporter.worker ??= spawn(exporter))

const buffers = (task: Task) => {
  if (task.kind === 'preview') return task.printed.flatMap((p) => (p.job ? [p.job.buffer] : []))
  if (task.kind === 'out') return [...task.jobs, ...task.files].map((b) => b.buffer)
  return []
}

function run<K extends Task['kind']>(job: Job, editor: Editor, make: () => Extract<Task, { kind: K }>): Promise<Replies[K]> {
  const next = job.queue.then(() => {
    if (job.stale) reset(job)
    const w = (job.worker ??= spawn(job))
    const { engine } = editor
    const n = engine.fontsAdded()
    const from = job.fonts
    const fonts = Array.from({ length: Math.max(0, n - from) }, (_, i): [number, Uint8Array] => [from + i, engine.font(from + i)])
    const keep = Object.keys(editor.snapshot.images)
    job.images.forEach((h) => keep.includes(h) || job.images.delete(h))
    const files = keep
      .filter((h) => !job.images.has(h))
      .flatMap((h) => {
        const bytes = engine.imageFile(h)
        return bytes ? [[h, bytes] as const] : []
      })
    const key = engine.profileKey()
    const profile = key === job.profile ? {} : { profile: engine.profile() ?? null }
    const task: Task = make()
    const images = files.map(([, bytes]) => bytes)
    return new Promise<Replies[K]>((done, fail) => {
      w.onmessage = ({ data }: MessageEvent<Reply>) => {
        if ('error' in data) {
          reset(job)
          return fail(new Error(data.error))
        }
        job.fonts = n
        files.forEach(([h]) => job.images.add(h))
        job.profile = key
        if (task.kind === 'preview') task.printed.forEach((p) => job.printed.set(p.id, p.key))
        done(data as Replies[K])
      }
      w.onerror = (e) => {
        reset(job)
        fail(new Error(e.message))
      }
      const transfer = [...buffers(task), ...fonts.map(([, f]) => f.buffer), ...images.map((i) => i.buffer)]
      w.postMessage({ ...task, fonts, images, keep, ...profile } satisfies Request, transfer)
    })
  })
  job.queue = Promise.allSettled([next])
  return next
}

function pageIds(editor: Editor, indices: number[]) {
  const { pages } = editor.snapshot
  return indices.map((i) => {
    const p = pages[i]
    if (!p) throw new Error(`no page ${i + 1}`)
    return p.id
  })
}

export const exportFile = (editor: Editor, out: Out) =>
  run(exporter, editor, () => {
    const ids = pageIds(editor, out.pages)
    if (!('ppi' in out)) {
      const files = out.type === 'application/zip' ? editor.engine.packageFiles(out.title) : []
      return { kind: 'out', out, jobs: [editor.engine.print(ids)], names: [], files }
    }
    const { labels } = editor.snapshot
    const ext = out.type === 'image/png' ? 'png' : 'jpg'
    const names = out.pages.map((i) => `${out.title}-${new Set(labels).size === labels.length ? labels[i] : i + 1}.${ext}`)
    return { kind: 'out', out, jobs: ids.map((id) => editor.engine.print([id])), names, files: [] }
  }).then((r) => r.file)

async function importFile(editor: Editor, bytes: Uint8Array, name: string, apply: (file: Uint8Array) => unknown) {
  const { parts, lost } = await run(exporter, editor, () => ({ kind: 'source', source: { bytes, name } }))
  await apply(Engine.buildFile(name, parts))
  if (lost.length) editor.say(`Not kept from ${name}: ${lost.join(', ')}.`)
}

export const preview = (editor: Editor, p: Preview) =>
  run(previewer, editor, () => ({
    kind: 'preview',
    preview: p,
    printed: editor.snapshot.pages.map(({ id }) => {
      const key = editor.engine.printed(id)!
      return { id, key, job: previewer.printed.get(id) === key ? null : editor.engine.print([id]) }
    }),
  }))

export async function save(editor: Editor, as: boolean) {
  const bytes = editor.engine.save()
  const version = editor.engine.version()
  const { name } = editor.file
  if (!pickers.showSaveFilePicker) {
    download(bytes, name, 'application/x-satz')
    return editor.saved(editor.file, version)
  }
  let handle = as ? null : editor.file.handle
  if (handle && (await handle.requestPermission({ mode: 'readwrite' })) !== 'granted') handle = null
  if (handle && handle.name !== name) await handle.move?.(name).catch((e: unknown) => editor.fail(`Could not rename the file to ${name}: ${(e as Error).message}.`))
  if (handle?.name !== name) handle = null
  handle ??= await pickers.showSaveFilePicker({ suggestedName: name, types: TYPES })
  const out = await handle.createWritable()
  await out.write(bytes as Uint8Array<ArrayBuffer>)
  await out.close()
  editor.saved({ name: handle.name, handle }, version)
}

export function ask(question: string, yes: string): Promise<boolean> {
  const d = document.createElement('dialog')
  d.className = 'ask'
  d.innerHTML = '<form method="dialog"><p></p><div><button value="" class="button" autofocus>Cancel</button><button value="yes" class="button danger"></button></div></form>'
  d.querySelector('p')!.textContent = question
  d.querySelector('[value=yes]')!.textContent = yes
  document.body.append(d)
  d.showModal()
  return new Promise((done) =>
    d.addEventListener(
      'close',
      () => {
        d.remove()
        done(d.returnValue === 'yes')
      },
      { once: true },
    ),
  )
}

export const autosaving = (editor: Editor) => editor.autosaves && !editor.autosaveFailed

const kept = (editor: Editor) => !editor.dirty || (autosaving(editor) && !!editor.project)

export const discard = async (editor: Editor) => kept(editor) || ask(`Discard unsaved changes to ${editor.file.name}?`, 'Discard')

async function load(editor: Editor, file: File, handle: Handle | null) {
  if (!(await discard(editor))) return
  try {
    const bytes = new Uint8Array(await file.arrayBuffer())
    if (imports(file.name)) await importFile(editor, bytes, file.name, (b) => begin(editor, b, { name: file.name.replace(/\.\w+$/, '.satz'), handle: null }))
    else await begin(editor, bytes, { name: file.name, handle })
  } catch (e) {
    return editor.fail(`Could not open ${file.name}: ${(e as Error).message}. Choose a .satz file saved by Satz, an SVG, a PDF or a Figma file.`)
  }
  await findGranted(editor)
}

export async function open(editor: Editor) {
  if (!pickers.showOpenFilePicker) return pick('.satz,.svg,.pdf,.fig', false, ([file]) => file && load(editor, file, null))
  try {
    const [handle] = await pickers.showOpenFilePicker({ types: OPENS })
    await load(editor, await handle.getFile(), handle)
  } catch (e) {
    if ((e as Error).name !== 'AbortError') editor.fail(`Could not open a file: ${(e as Error).message}.`)
  }
}

let input: HTMLInputElement | undefined

function pick(accept: string, multiple: boolean, picked: (files: File[]) => unknown) {
  const chooser = Object.assign((input ??= document.createElement('input')), { type: 'file', accept, multiple, value: '' })
  chooser.onchange = () => picked([...(chooser.files ?? [])])
  chooser.click()
}

async function keep(editor: Editor, bytes: Uint8Array) {
  const face: Typeface = editor.addFont(bytes)
  await store('fonts')
    .then((s) => result(s.put(bytes, face.hash)))
    .catch((e: unknown) => editor.fail(`${face.name} is used now but not kept for the next visit: ${(e as Error).message}.`))
  return face
}

async function addFont(editor: Editor, file: File) {
  try {
    await keep(editor, new Uint8Array(await file.arrayBuffer()))
  } catch (e) {
    editor.fail(`Could not add ${file.name}: ${(e as Error).message}. Choose a .ttf, .otf, .woff or .woff2 file.`)
  }
}

async function placeImage(editor: Editor, file: File, handle: Handle | null = null) {
  try {
    const bytes = new Uint8Array(await file.arrayBuffer())
    if (!imports(file.name) && handle && editor.snapshot.linkImages) {
      const hash = editor.loadImage(bytes, file.name, true)
      if (!hash) return
      return await result((await store('links')).put(handle, hash))
    }
    if (!imports(file.name)) return void editor.loadImage(bytes, file.name)
    await importFile(editor, bytes, file.name, (b) => {
      editor.engine.takeClip(b)
      editor.set({ clip: null })
      editor.paste()
    })
  } catch (e) {
    editor.fail(`Could not place ${file.name}: ${(e as Error).message}.`)
  }
}

export const addFonts = (editor: Editor) =>
  pick('.ttf,.otf,.woff,.woff2', true, async (files) => {
    for (const file of files) await addFont(editor, file)
  })

export const pickProfile = (editor: Editor) =>
  pick('.icc,.icm', false, async ([file]) => {
    if (!file) return
    try {
      editor.setProfile(new Uint8Array(await file.arrayBuffer()))
    } catch (e) {
      editor.fail(`Could not use ${file.name}: ${(e as Error).message}.`)
    }
  })

export async function placeImages(editor: Editor) {
  if (!editor.snapshot.linkImages || !pickers.showOpenFilePicker)
    return pick('.png,.jpg,.jpeg,.svg,.pdf,.fig', true, async (files) => {
      for (const file of files) await placeImage(editor, file)
    })
  try {
    for (const handle of await pickers.showOpenFilePicker({ types: PLACES, multiple: true })) await placeImage(editor, await handle.getFile(), handle)
  } catch (e) {
    if ((e as Error).name !== 'AbortError') editor.fail(`Could not place a file: ${(e as Error).message}.`)
  }
}

export async function drop(editor: Editor, files: File[], handles: Promise<Handle | null>[] = []) {
  for (const [i, file] of files.entries()) {
    const ext = file.name.split('.').pop()!.toLowerCase()
    const handle = (await handles[i]?.catch(() => null)) ?? null
    if (ext === 'satz' || (editor.home && imports(file.name))) await load(editor, file, handle)
    else if (['ttf', 'otf', 'woff', 'woff2'].includes(ext)) await addFont(editor, file)
    else if (!editor.home && ['png', 'jpg', 'jpeg', 'svg', 'pdf', 'fig'].includes(ext)) await placeImage(editor, file, handle)
    else editor.fail(`Could not use ${file.name}. Drop a .satz document, ${editor.home ? 'an SVG, PDF' : 'a PNG, JPEG, SVG, PDF'} or Figma file or a .ttf, .otf, .woff or .woff2 font.`)
  }
}

export function receive(editor: Editor) {
  const from = window.opener as Window | null
  if (!from) return
  const hear = ({ source, origin, data }: MessageEvent<unknown>) => {
    if (source !== from || !(data instanceof File) || !data.name.toLowerCase().endsWith('.satz')) return
    removeEventListener('message', hear)
    void ask(`Let ${origin} open ${data.name}?`, 'Open').then((yes) => void (yes && drop(editor, [data])))
  }
  addEventListener('message', hear)
  from.postMessage('satz-ready', '*')
}

type LocalFont = { fullName: string; family: string; style: string; postscriptName: string; blob(): Promise<Blob> }
const local = globalThis as { queryLocalFonts?: () => Promise<LocalFont[]> }
export const canFindFonts = !!local.queryLocalFonts
let locals: LocalFont[] = []
const heard = new Set<() => void>()

export const useLocalFonts = () =>
  useSyncExternalStore(
    (f) => {
      heard.add(f)
      return () => heard.delete(f)
    },
    () => locals,
  )

export async function readLocalFonts(editor?: Editor) {
  try {
    locals = await local.queryLocalFonts!()
  } catch (e) {
    editor?.fail(`Could not read the fonts on this computer: ${(e as Error).message}. Allow access to local fonts, or add them with Add font.`)
    return false
  }
  heard.forEach((f) => f())
  return true
}

if (canFindFonts)
  navigator.permissions.query({ name: 'local-fonts' as PermissionName }).then(
    (p) => p.state === 'granted' && readLocalFonts(),
    () => {},
  )

export async function addLocalFont(editor: Editor, f: LocalFont) {
  try {
    return await keep(editor, new Uint8Array(await (await f.blob()).arrayBuffer()))
  } catch (e) {
    editor.fail(`Could not add ${f.fullName}: ${(e as Error).message}.`)
  }
}

export async function findFonts(editor: Editor) {
  const missing: Typeface[] = editor.snapshot.missingFonts.map((m) => m.font)
  if (!(await readLocalFonts(editor))) return
  let found = 0
  for (const f of locals.filter((f) => missing.some((m) => m.name === f.fullName))) {
    try {
      const bytes = new Uint8Array(await (await f.blob()).arrayBuffer())
      if (!missing.some((m) => m.hash === typeface(bytes).hash)) continue
      await keep(editor, bytes)
      found++
    } catch {
      continue
    }
  }
  editor.say(found < missing.length ? `Found ${found} of ${missing.length} missing fonts on this computer. Add the others with Add font.` : `Found ${found} of ${missing.length} missing fonts on this computer.`)
}

export async function findGranted(editor: Editor) {
  const { links, images } = editor.snapshot
  for (const hash of Object.keys(links).filter((h) => !(h in images))) {
    const handle = await link(hash)
    const file = handle && (await handle.queryPermission({ mode: 'read' })) === 'granted' && (await handle.getFile().catch(() => null))
    if (file) await readLink(editor, hash, file, handle).catch((e: unknown) => editor.fail(`Could not read ${file.name}: ${(e as Error).message}.`))
  }
  if (!canFindFonts || !editor.snapshot.missingFonts.length) return
  const p = await navigator.permissions.query({ name: 'local-fonts' as PermissionName }).catch(() => null)
  if (p?.state === 'granted') await findFonts(editor)
}

const link = (hash: string) =>
  store('links').then(
    (s) => result<Handle | undefined>(s.get(hash)),
    () => undefined,
  )

async function readLink(editor: Editor, hash: string, file: File, handle: Handle | null) {
  const bytes = new Uint8Array(await file.arrayBuffer())
  const to = editor.registerImage(bytes)
  if (to !== hash) editor.apply({ type: 'relink', image: hash, to, name: file.name })
  if (handle) await result((await store('links')).put(handle, to))
}

export async function relink(editor: Editor, hash: string) {
  const failed = (e: unknown) => (e as Error).name !== 'AbortError' && editor.fail(`Could not read the image: ${(e as Error).message}.`)
  if (!pickers.showOpenFilePicker) return pick('.png,.jpg,.jpeg', false, ([file]) => file && readLink(editor, hash, file, null).catch(failed))
  try {
    const kept = await link(hash)
    const file = kept && (await kept.requestPermission({ mode: 'read' })) === 'granted' && (await kept.getFile().catch(() => null))
    if (file) return await readLink(editor, hash, file, kept)
    const [handle] = await pickers.showOpenFilePicker({ types: IMAGES })
    await readLink(editor, hash, await handle.getFile(), handle)
  } catch (e) {
    failed(e)
  }
}

export const canLink = !!pickers.showOpenFilePicker
