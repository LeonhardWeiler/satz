import type { Node, Snapshot } from './model'

export type Match = { story: string; at: number; end: number }

export type Query = { find: string; replace: string; matchCase: boolean; words: boolean; style: string }

export const NO_QUERY: Query = { find: '', replace: '', matchCase: false, words: false, style: '' }

const storiesOf = (snapshot: Snapshot) => {
  const heads: string[] = []
  const walk = (nodes: Node[]): void =>
    nodes.forEach((n) => {
      if (n.kind === 'text' && n.story === n.id) heads.push(n.id)
      if ('children' in n) walk(n.children)
    })
  for (const p of [...snapshot.pages, ...snapshot.masters]) walk(p.children)
  return heads
}

export function nextMatch(snapshot: Snapshot, all: Match[], from: Match | null, d: 1 | -1) {
  if (!from) return all.at(d > 0 ? 0 : -1)
  const order = new Map(storiesOf(snapshot).map((id, i) => [id, i]))
  const ahead = (m: Match) => {
    const texts = order.get(m.story)! - order.get(from.story)!
    return (texts || (d > 0 ? m.at - from.end : m.end - from.at)) * d >= 0
  }
  return d > 0 ? (all.find(ahead) ?? all[0]) : (all.findLast(ahead) ?? all.at(-1))
}

export function matches(snapshot: Snapshot, { find, matchCase, words, style }: Query): Match[] {
  if (!find) return []
  const escaped = find.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const re = new RegExp(words ? `(?<![\\p{L}\\p{N}_])${escaped}(?![\\p{L}\\p{N}_])` : escaped, `gu${matchCase ? '' : 'i'}`)
  return storiesOf(snapshot).flatMap((story) => {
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
