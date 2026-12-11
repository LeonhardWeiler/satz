import { expect, test } from 'vite-plus/test'
import { exportTarget, pasted } from './App.logic'

test('an export names its file by title, format and page', () => {
  expect(exportTarget('Poster', 'pdf', [0, 1], 2)).toMatchObject({ kind: 'PDF', file: 'Poster.pdf', type: 'application/pdf', done: 'Exported Poster.pdf.' })
  expect(exportTarget('Poster', 'jpeg', [1], 3)).toMatchObject({ kind: 'JPEG', file: 'Poster-2.jpg', type: 'image/jpeg' })
  expect(exportTarget('Poster', 'png', [0], 1)).toMatchObject({ file: 'Poster.png', type: 'image/png' })
  expect(exportTarget('Poster', 'png', [0, 1, 2], 3)).toMatchObject({ file: 'Poster.zip', type: 'application/zip', done: 'Exported 3 pages as Poster.zip.' })
  expect(exportTarget('Poster', 'zip', [0], 1)).toMatchObject({ kind: 'package', file: 'Poster.zip' })
})

test('a paste prefers copied layers, then images, then new text, then the editor clipboard', () => {
  const png = new File([], 'a.png', { type: 'image/png' })
  const gif = new File([], 'a.gif', { type: 'image/gif' })
  expect(pasted('layers', [png], 'text', null)).toEqual({ kind: 'clip', clip: 'layers' })
  expect(pasted('', [gif, png], 'text', null)).toEqual({ kind: 'images', images: [png] })
  expect(pasted('', [gif], 'a\r\nb', null)).toEqual({ kind: 'text', text: 'a\nb' })
  expect(pasted('', [], 'same', 'same')).toEqual({ kind: 'own' })
  expect(pasted('', [], '  ', null)).toEqual({ kind: 'own' })
})
