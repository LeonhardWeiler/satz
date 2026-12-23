import { expect, it } from 'vite-plus/test'
import { read } from './presence'

it('takes over only what others may send', () => {
  const at = { page: 'p', at: [1, 2], selection: ['a'], caret: ['t', 3] }
  expect(read(' Ada ', JSON.stringify(at))).toEqual({ ...at, name: 'Ada' })
  expect(read(' ', '{"at":[1,"2"],"selection":"abc","caret":["t",null]}')).toEqual({ name: 'Guest', page: 'undefined', at: null, selection: [], caret: null })
  expect(() => read('Ada', 'null')).toThrow()
})
