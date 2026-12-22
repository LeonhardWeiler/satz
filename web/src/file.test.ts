import { expect, it, vi } from 'vite-plus/test'
import type { Editor } from './editor'
import { exportFile, once, removeFont } from './file'

it('once caches a result and retries after a rejection', async () => {
  let calls = 0
  const load = once(() => (++calls === 1 ? Promise.reject(new Error('offline')) : Promise.resolve(calls)))
  await expect(load()).rejects.toThrow('offline')
  expect(await load()).toBe(2)
  expect(await load()).toBe(2)
  expect(calls).toBe(2)
})

it('export sends added fonts once and an image again once it left the document and came back', async () => {
  const sent: [number[], string[], string[]][] = []
  vi.stubGlobal(
    'Worker',
    class {
      onmessage?: (e: { data: object }) => void
      terminate() {}
      postMessage(m: { fonts: [number, Uint8Array][]; images: Uint8Array[]; keep: string[] }) {
        sent.push([m.fonts.map(([id, f]) => id + f[0]!), m.images.map((i) => new TextDecoder().decode(i)), m.keep])
        queueMicrotask(() => this.onmessage!({ data: { file: new Uint8Array() } }))
      }
    },
  )
  let images = {}
  const editor = {
    get snapshot() {
      return { images, pages: [{ id: 'p' }] }
    },
    engine: { fontsAdded: () => 5, fontsBundled: () => 4, font: (i: number) => Uint8Array.of(i), imageFile: (h: string) => new TextEncoder().encode(h), profileKey: () => 'k', profile: () => undefined, print: () => new Uint8Array() },
  } as unknown as Editor
  for (const i of [{ a: 'RGB' }, {}, { a: 'RGB' }]) {
    images = i
    await exportFile(editor, { type: 'application/pdf', pages: [0], title: '' })
  }
  expect(sent).toEqual([
    [[0, 2, 4, 6, 8], ['a'], ['a']],
    [[], [], []],
    [[], ['a'], ['a']],
  ])
})

it('a font removed during an export leaves it to finish, and the next one starts a worker without the font', async () => {
  const workers: { onmessage?: (e: { data: object }) => void; terminate: () => void }[] = []
  const posted: number[] = []
  let sent = () => {}
  const post = () => new Promise<void>((done) => (sent = done))
  vi.stubGlobal(
    'Worker',
    class {
      at = workers.push(this) - 1
      terminate = vi.fn()
      postMessage() {
        posted.push(this.at)
        sent()
      }
    },
  )
  const editor = {
    snapshot: { images: {}, pages: [{ id: 'p' }] },
    removeFont: () => {},
    engine: { fontsAdded: () => 0, profileKey: () => 'k', profile: () => undefined, print: () => new Uint8Array() },
  } as unknown as Editor
  await removeFont(editor, 'x').catch(() => {})
  const out = { type: 'application/pdf' as const, pages: [0], title: '' } satisfies Parameters<typeof exportFile>[1]
  let posting = post()
  const first = exportFile(editor, out)
  await posting
  await removeFont(editor, 'x').catch(() => {})
  expect(workers[posted[0]!]!.terminate).not.toHaveBeenCalled()
  posting = post()
  const second = exportFile(editor, out)
  workers[posted[0]!]!.onmessage?.({ data: { file: Uint8Array.of(1) } })
  expect(await first).toEqual(Uint8Array.of(1))
  await posting
  expect(workers[posted[0]!]!.terminate).toHaveBeenCalled()
  expect(posted[1]).not.toBe(posted[0])
  workers[posted[1]!]!.onmessage?.({ data: { file: Uint8Array.of(2) } })
  expect(await second).toEqual(Uint8Array.of(2))
})
