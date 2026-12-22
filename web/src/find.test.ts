import { expect, it } from 'vite-plus/test'
import { nextMatch, type Match } from './find'
import type { Snapshot } from './model'

const text = (id: string) => ({ kind: 'text', id, story: id })
const snapshot = { pages: [{ children: [text('a'), { kind: 'group', children: [text('b')] }] }, { children: [text('c')] }], masters: [] } as unknown as Snapshot
const [a0, a4, c2] = [
  { story: 'a', at: 0, end: 2 },
  { story: 'a', at: 4, end: 6 },
  { story: 'c', at: 2, end: 4 },
]

it.each<[string, Match | null, Match, Match]>([
  ['no caret', null, a0, c2],
  ['a selected match', a4, c2, a0],
  ['a caret between two matches', { story: 'a', at: 3, end: 3 }, a4, a0],
  ['a caret behind the last match of its text', { story: 'a', at: 9, end: 9 }, c2, a4],
  ['a text without a match', { story: 'b', at: 0, end: 0 }, c2, a4],
  ['a caret behind the last match of all', { story: 'c', at: 9, end: 9 }, a0, c2],
  ['a caret before the first match of all', { story: 'a', at: 0, end: 0 }, a0, c2],
])('from %s the search goes on in document order and around the end', (_, from, next, previous) => {
  expect([1, -1].map((d) => nextMatch(snapshot, [a0, a4, c2], from, d as 1 | -1))).toEqual([next, previous])
})
