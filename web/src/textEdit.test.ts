import { expect, test } from 'vite-plus/test'
import type { Editor } from './editor'
import type { Command, Typeface } from './model'
import { carried, format, lorem } from './textEdit'

test('lorem before the caret becomes that many words of lorem ipsum, ten without a count and at least one', () => {
  expect(lorem('Hi lorem3')).toEqual({ length: 6, text: 'Lorem ipsum dolor.' })
  expect(lorem('Lorem')?.text).toBe('Lorem ipsum dolor sit amet consectetur adipiscing elit sed do.')
  expect(lorem('x lorem0')?.text).toBe('Lorem.')
  expect(lorem('xlorem')).toBeNull()
  expect(lorem('lorem ')).toBeNull()
})

const face = (family: string, style: string): Typeface => ({ family, style, name: `${family} ${style}`, hash: family + style })
const fonts = ['Regular', 'Bold', 'Italic', 'Bold Italic'].map((s) => face('Serif', s)).concat(face('Mono', 'Regular'))

function press(key: 'b' | 'i', runs: [number, string][], range?: [number, number]) {
  const sent: unknown[] = []
  const said: string[] = []
  const node = { kind: 'text', id: 't' }
  format(
    {
      editing: range && { id: 't', anchor: range[0], focus: range[1] },
      nodes: new Map([['t', { node }]]),
      selected: () => [node],
      storyOf: () => ({ spans: runs.map(([len, hash]) => ({ len, font: fonts.find((f) => f.hash === hash) })) }),
      snapshot: { fonts },
      endTyping: () => {},
      batch: (f: () => void) => f(),
      say: (s: string) => said.push(s),
      apply: (c: Command) => c.type === 'format' && sent.push([c.range, c.font?.hash]),
    } as unknown as Editor,
    { face: key },
  )
  return [...sent, ...said]
}

test.each([
  ['one font is set on the whole text', 'b', [[4, 'SerifRegular']], undefined, [[null, 'SerifBold']]],
  [
    'bold keeps the italic of a run',
    'b',
    [
      [5, 'SerifRegular'],
      [4, 'SerifItalic'],
      [5, 'SerifRegular'],
    ],
    undefined,
    [
      [[0, 5], 'SerifBold'],
      [[5, 9], 'SerifBold Italic'],
      [[9, 14], 'SerifBold'],
    ],
  ],
  [
    'bold everywhere comes off and the italic stays',
    'b',
    [
      [5, 'SerifBold'],
      [4, 'SerifBold Italic'],
    ],
    undefined,
    [
      [[0, 5], 'SerifRegular'],
      [[5, 9], 'SerifItalic'],
    ],
  ],
  [
    'bold on a part goes to the rest',
    'b',
    [
      [5, 'SerifBold'],
      [4, 'SerifItalic'],
    ],
    undefined,
    [[[5, 9], 'SerifBold Italic']],
  ],
  [
    'a selection changes only what it covers',
    'i',
    [
      [5, 'SerifRegular'],
      [4, 'SerifBold'],
      [3, 'SerifRegular'],
    ],
    [3, 7],
    [
      [[3, 5], 'SerifItalic'],
      [[5, 7], 'SerifBold Italic'],
    ],
  ],
  [
    'a family without the style stays and is named',
    'b',
    [
      [5, 'SerifRegular'],
      [4, 'MonoRegular'],
    ],
    undefined,
    [[[0, 5], 'SerifBold'], 'No Mono Bold in this document.'],
  ],
  [
    'a family without the style does not keep bold on',
    'b',
    [
      [5, 'SerifBold'],
      [4, 'MonoRegular'],
    ],
    undefined,
    [[[0, 5], 'SerifRegular']],
  ],
] as const)('%s', (_, key, runs, range, out) => {
  expect(press(key, runs as unknown as [number, string][], range as unknown as [number, number] | undefined)).toEqual(out)
})

test.each([
  ['inserted before the caret', 'one two', 'and one two', 4, 8],
  ['inserted after it', 'one two', 'one two six', 4, 4],
  ['cut before it', 'one two', 'two', 5, 1],
  ['cut around it', 'one two six', 'one six', 6, 4],
  ['unchanged', 'one', 'one', 2, 2],
])('the caret stays at its place in a text that others change: %s', (_, before, after, at, to) => {
  expect(carried(before, after, { anchor: at, focus: at })).toEqual({ anchor: to, focus: to })
})
