import { expect, it, vi } from 'vite-plus/test'
import type { Editor } from './editor'
import { exportFile, once } from './file'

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
