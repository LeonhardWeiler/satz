import type { Lang } from './types'

const urls = import.meta.glob<string>('./hyph/*.bin', { query: '?url&no-inline', import: 'default', eager: true })
const loading = new Map<Lang, Promise<Uint8Array>>()

const fetched = (lang: Lang) =>
  fetch(urls[`./hyph/${lang}.bin`]!).then(async (r) => {
    if (!r.ok) throw new Error(`${r.status} ${r.statusText}`)
    return new Uint8Array(await r.arrayBuffer())
  })

export async function patterns(wanted: Lang[], add: (lang: Lang, bytes: Uint8Array) => void) {
  const got = await Promise.allSettled(
    wanted.map(async (lang) => {
      const bytes = loading.get(lang) ?? fetched(lang)
      loading.set(lang, bytes)
      bytes.catch(() => loading.delete(lang))
      add(lang, await bytes)
    }),
  )
  return got.some((g) => g.status === 'fulfilled')
}
