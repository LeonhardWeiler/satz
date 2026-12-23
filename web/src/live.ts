import type { Editor } from './editor'
import { ask, begin, openProject, projects } from './file'
import { own, read } from './presence'
import { settings, subscribeSettings } from './settings'

const [HELLO, UPDATE, SNAPSHOT, CAUGHT_UP, SAVED, PRESENCE, LEFT, GONE, REFUSED] = [0, 1, 2, 3, 4, 5, 6, 7, 8]
const HEAD = 9
const PEER = 5
const BLINK = 60
const PACE = 100
const MAX = 60 << 20
const TAIL = 256 << 10

export type Shared = { secret: string; id: string; seq: number; known: Uint8Array }
export type Live = { edit: string | undefined; view: string; state: keyof typeof LIVE; shared: () => Shared; end: () => void; remove: () => void }

export const LIVE = { connecting: 'Connecting…', live: 'Live', offline: 'Offline, your edits are sent later' } as const

const utf8 = new TextEncoder()
const base64 = (b: Uint8Array) => b.toBase64({ alphabet: 'base64url', omitPadding: true })
const join = (...parts: ArrayLike<number>[]) => {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0))
  let at = 0
  for (const p of parts) {
    out.set(p, at)
    at += p.length
  }
  return out
}
const number = (n: number) => new Uint8Array(new BigUint64Array([BigInt(n)]).buffer)
const numberIn = (b: Uint8Array) => Number(new DataView(b.buffer, b.byteOffset).getBigUint64(1, true))

async function derive(secret: Uint8Array<ArrayBuffer>, info: string, bytes: number) {
  const key = await crypto.subtle.importKey('raw', secret, 'HKDF', false, ['deriveBits'])
  return new Uint8Array(await crypto.subtle.deriveBits({ name: 'HKDF', hash: 'SHA-256', salt: new Uint8Array(), info: utf8.encode(info) }, key, bytes * 8))
}

export async function keys(link: string) {
  const edits = link.startsWith('edit=')
  const secret = Uint8Array.fromBase64(link.slice(5), { alphabet: 'base64url' })
  if (secret.length !== 16) throw new Error('the link is incomplete')
  const view = edits ? await derive(secret, 'view', 16) : secret
  const [id, key, write] = await Promise.all([derive(view, 'id', 16), derive(view, 'key', 32), edits ? derive(secret, 'write', 32) : null])
  return { id: id.toHex(), key: await crypto.subtle.importKey('raw', key, 'AES-GCM', false, ['encrypt', 'decrypt']), write, view: `view=${base64(view)}` }
}
type Keys = Awaited<ReturnType<typeof keys>>

async function seal(key: CryptoKey, kind: number, name: string, data: Uint8Array) {
  const iv = crypto.getRandomValues(new Uint8Array(12))
  const title = utf8.encode(name)
  const plain = join(new Uint8Array(new Uint16Array([title.length]).buffer), title, data)
  return join(iv, new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: new Uint8Array([kind]) }, key, plain)))
}

async function unseal(key: CryptoKey, kind: number, b: Uint8Array<ArrayBuffer>) {
  const plain = new Uint8Array(await crypto.subtle.decrypt({ name: 'AES-GCM', iv: b.subarray(0, 12), additionalData: new Uint8Array([kind]) }, key, b.subarray(12)))
  const at = 2 + plain[0]! + plain[1]! * 256
  return { name: new TextDecoder().decode(plain.subarray(2, at)), data: plain.subarray(at) }
}

function dial({ id, write }: Keys, since: number, create: boolean, heard: (frame: Uint8Array<ArrayBuffer>) => Promise<void> | void, closed: (e: Error) => void) {
  const socket = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/live/${id}`)
  socket.binaryType = 'arraybuffer'
  socket.onopen = () => socket.send(join([HELLO, +create], number(since), write ?? []))
  let work = Promise.resolve()
  socket.onmessage = ({ data }: MessageEvent<ArrayBuffer>) => {
    work = work
      .then(() => heard(new Uint8Array(data)))
      .catch((e: unknown) => {
        socket.close()
        closed(e as Error)
      })
  }
  socket.onclose = () => void work.then(() => closed(new Error('there is no connection to the server')))
  return socket
}

type Item = { seq: number; name?: string; data?: Uint8Array }

function connect(editor: Editor, project: string, { secret, id, ...at }: Shared, k: Keys, create: boolean) {
  const { engine } = editor
  let { seq, known } = at
  let socket: WebSocket
  let unsaved: { name: string; data: Uint8Array }[] = []
  let inbox: Item[] = []
  let caughtUp = false
  let ended = false
  let wait = 1000
  let whole = 0
  let tail = 0
  let named = create ? '' : editor.file.name
  let shown = ''
  let blink: ReturnType<typeof setTimeout> | undefined
  let timer: ReturnType<typeof setTimeout> | undefined
  let retry: ReturnType<typeof setTimeout> | undefined
  let outbox = Promise.resolve()

  const show = (state: Live['state']) => editor.live?.state !== state && editor.set({ live: { ...live, state } })
  const post = (kind: number, name: string, data: Uint8Array, before: ArrayLike<number> = []) => {
    const to = socket
    outbox = outbox.then(async () => {
      const sealed = await seal(k.key, kind, name, data)
      if (to.readyState === WebSocket.OPEN) to.send(join([kind], before, sealed))
    })
  }
  const settle = () => {
    if (!unsaved.length && !inbox.length) known = engine.shared()
  }
  const send = (all = false) => {
    const {
      file: { name },
      dirty,
    } = editor
    const data = engine.share(all) ?? (name === named ? null : new Uint8Array())
    if (!dirty && editor.dirty) editor.saved(editor.file, engine.version())
    if (!data) return false
    if (data.length > MAX) {
      live.end()
      editor.fail('This project is too large to share: more than 60 MB with its images.')
      return true
    }
    named = name
    unsaved.push({ name, data })
    post(UPDATE, name, data)
    return true
  }
  const flush = () => {
    clearTimeout(timer)
    timer = undefined
    if (!ended && caughtUp && k.write && !editor.version) send()
  }
  const compact = () => {
    if (unsaved.length || inbox.length || tail < Math.max(TAIL, whole) || send(true)) return
    const data = engine.updates(new Uint8Array())
    if (data.length > MAX) return
    post(SNAPSHOT, editor.file.name, data, number(seq))
    whole = data.length
    tail = 0
  }
  const apply = () => {
    if (!caughtUp || !inbox.length || editor.dragging || editor.version) return
    const news = inbox
    inbox = []
    const name = news.findLast((i) => i.name)?.name
    const renamed = name && name !== named && editor.file.name === named
    if (name) named = name
    editor.receive(
      news.flatMap((i) => (i.data?.length ? [i.data] : [])),
      renamed ? name : undefined,
    )
    seq = news.at(-1)!.seq
    settle()
  }
  const appear = () => {
    blink = undefined
    if (!caughtUp) return
    const me = JSON.stringify(own(editor))
    if (me + settings.name === shown) return
    shown = me + settings.name
    post(PRESENCE, settings.name, utf8.encode(me))
  }
  const move = () => {
    if (editor.others.size) blink ??= setTimeout(appear, BLINK)
  }
  const watch = () => {
    if (editor.project !== project) return live.end()
    move()
    apply()
    timer ??= setTimeout(flush, PACE)
  }

  const heard = async (f: Uint8Array<ArrayBuffer>) => {
    if (ended) return
    const [kind] = f
    if (kind === HELLO) {
      if (numberIn(f) >= seq) return
      seq = 0
      unsaved = []
      engine.goLive(new Uint8Array())
    } else if (kind === UPDATE || kind === SNAPSHOT) {
      const at = numberIn(f)
      const body = f.subarray(HEAD)
      if (kind === SNAPSHOT) [whole, tail] = [body.length, 0]
      else tail += body.length
      if (!body.length) return
      inbox.push({ seq: at, ...(await unseal(k.key, kind, body)) })
      apply()
    } else if (kind === CAUGHT_UP) {
      caughtUp = true
      wait = 1000
      apply()
      for (const { name, data } of unsaved) post(UPDATE, name, data)
      show('live')
      flush()
      shown = ''
      appear()
    } else if (kind === SAVED) {
      create = false
      tail += unsaved.shift()?.data.length ?? 0
      if (inbox.length) inbox.push({ seq: numberIn(f) })
      else seq = numberIn(f)
      settle()
      compact()
    } else if (kind === PRESENCE || kind === LEFT) {
      const peer = new DataView(f.buffer).getUint32(1, true)
      const other =
        kind === PRESENCE &&
        (await unseal(k.key, kind, f.subarray(PEER))
          .then(({ name, data }) => read(name, new TextDecoder().decode(data)))
          .catch(() => null))
      if (other === null) return
      const others = new Map(editor.others)
      if (other && !others.has(peer)) shown = ''
      if (other) others.set(peer, other)
      else others.delete(peer)
      editor.meet(others)
      if (!shown) appear()
    } else if (kind === GONE) {
      live.end()
      editor.say('This project is no longer shared. You keep your copy.')
    } else if (kind === REFUSED) throw new Error(`the server refused it, ${new TextDecoder().decode(f.subarray(1))}`)
  }
  const closed = (e: Error) => {
    if (ended) return
    if (editor.live?.state !== 'offline') console.warn(`Sharing: ${e.message}`)
    caughtUp = false
    if (editor.others.size) editor.meet(new Map())
    show('offline')
    clearTimeout(retry)
    retry = setTimeout(open, wait)
    wait = Math.min(wait * 2, 30000)
  }
  const open = () => {
    clearTimeout(retry)
    socket = dial(k, seq, create, heard, closed)
  }
  const online = () => editor.live?.state === 'offline' && open()

  const live: Live = {
    edit: k.write ? `${location.origin}/#${secret}` : undefined,
    view: `${location.origin}/#${k.view}`,
    state: 'connecting',
    shared: () => ({ secret, id, seq, known }),
    end: () => {
      if (ended) return
      ended = true
      clearTimeout(timer)
      clearTimeout(retry)
      clearTimeout(blink)
      off()
      offSettings()
      removeEventListener('online', online)
      removeEventListener('pointermove', move)
      socket.close()
      editor.meet(new Map())
      editor.set({ live: null })
    },
    remove: () => {
      socket.send(new Uint8Array([GONE]))
    },
  }
  const off = editor.subscribe(watch)
  const offSettings = subscribeSettings(move)
  addEventListener('online', online)
  addEventListener('pointermove', move)
  open()
  editor.set({ live })
}

export async function share(editor: Editor) {
  const { project } = editor
  if (!project || editor.live) return
  const secret = `edit=${base64(crypto.getRandomValues(new Uint8Array(16)))}`
  const k = await keys(secret)
  if (editor.project !== project) return
  editor.engine.goLive(new Uint8Array())
  connect(editor, project, { secret, id: k.id, seq: 0, known: new Uint8Array() }, k, true)
}

export async function unshare(editor: Editor) {
  if (await ask('Stop sharing? The link stops working and the project is deleted on the server. Everyone keeps their own copy.', 'Stop sharing')) editor.live?.remove()
}

export function resume(editor: Editor, shared: Shared, k: Keys) {
  editor.engine.goLive(shared.known)
  connect(editor, editor.project!, shared, k, !shared.seq)
}

const fetched = (k: Keys) =>
  new Promise<Item[]>((done, fail) => {
    const all: Item[] = []
    const socket = dial(
      k,
      0,
      false,
      async (f) => {
        const kind = f[0]!
        if (kind === UPDATE || kind === SNAPSHOT) all.push({ seq: numberIn(f), ...(await unseal(k.key, kind, f.subarray(HEAD))) })
        else if (kind === GONE) throw new Error('it is no longer shared')
        else if (kind === CAUGHT_UP) {
          done(all)
          socket.close()
        }
      },
      fail,
    )
  })

export const isLink = (hash: string) => /^#(edit|view)=/.test(hash)

export async function follow(editor: Editor, hash: string) {
  try {
    const secret = hash.slice(1)
    const k = await keys(secret)
    const own = (await projects()).find((p) => p.live?.id === k.id)
    if (own) return await openProject(editor, own.id, k.write ? secret : undefined)
    const all = await fetched(k)
    const updates = all.flatMap((i) => (i.data?.length ? [i.data] : []))
    const [first, ...rest] = updates
    if (!first) throw new Error('it is empty')
    await begin(editor, first, { name: all.findLast((i) => i.name)!.name!, handle: null }, rest)
    editor.engine.goLive(new Uint8Array())
    editor.receive(updates)
    connect(editor, editor.project!, { secret, id: k.id, seq: all.at(-1)!.seq, known: editor.engine.shared() }, k, false)
    if (!settings.name) editor.say('The others see you as Guest.', { label: 'Enter your name', run: () => editor.set({ dialog: 'share' }) })
  } catch (e) {
    editor.fail(`Could not open the shared project: ${(e as Error).message}.`)
  }
}
