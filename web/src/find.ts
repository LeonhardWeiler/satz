import type { Node, Snapshot } from './model'

export type Match = { story: string; at: number; end: number }

export type Query = { find: string; replace: string; matchCase: boolean; words: boolean; style: string }

export const NO_QUERY: Query = { find: '', replace: '', matchCase: false, words: false, style: '' }

export function matches(snapshot: Snapshot, { find, matchCase, words, style }: Query): Match[] {
  if (!find) return []
  const escaped = find.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const re = new RegExp(words ? `(?<![\\p{L}\\p{N}_])${escaped}(?![\\p{L}\\p{N}_])` : escaped, `gu${matchCase ? '' : 'i'}`)
  const heads: string[] = []
  const walk = (nodes: Node[]): void =>
    nodes.forEach((n) => {
      if (n.kind === 'text' && n.story === n.id) heads.push(n.id)
      if ('children' in n) walk(n.children)
    })
  for (const p of [...snapshot.pages, ...snapshot.masters]) walk(p.children)
  return heads.flatMap((story) => {
    const s = snapshot.stories[story]
    if (!s) throw new Error(`story ${story} is missing`)
    const { text, spans } = s
    return [...text.matchAll(re)].flatMap((m) => {
      let at = 0
      const span = spans.find((s) => (at += s.len) > m.index)
      return !style || span?.textStyle === style ? [{ story, at: m.index, end: m.index + m[0].length }] : []
    })
  })
}
