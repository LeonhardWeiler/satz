import { expect, test } from 'vite-plus/test'
import { lorem } from './textEdit'

test('lorem before the caret becomes that many words of lorem ipsum, ten without a count and at least one', () => {
  expect(lorem('Hi lorem3')).toEqual({ length: 6, text: 'Lorem ipsum dolor.' })
  expect(lorem('Lorem')?.text).toBe('Lorem ipsum dolor sit amet consectetur adipiscing elit sed do.')
  expect(lorem('x lorem0')?.text).toBe('Lorem.')
  expect(lorem('xlorem')).toBeNull()
  expect(lorem('lorem ')).toBeNull()
})
