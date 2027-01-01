import { always, eventually, now } from '@antithesishq/bombadil'
import { extract, weighted } from '@antithesishq/bombadil/browser'
import { proof, user } from './actions.ts'
import { look, type Rule } from './page.ts'

export { noConsoleErrors, noUncaughtExceptions, noUnhandledPromiseRejections } from '@antithesishq/bombadil/browser/defaults/properties'

const seen = extract(() => look())
const holds = (rule: Rule) => always(() => !(rule in seen.current.faults))
const ends = (state: 'blank' | 'busy' | 'held', seconds: number) => always(now(() => !!seen.current[state]).implies(eventually(() => !seen.current[state]).within(seconds, 'seconds')))

export const running = always(() => seen.current.notice === null)
export const shown = ends('blank', 10)
export const busy = ends('busy', 30)
export const held = ends('held', 5)
export const released = holds('held')
export const numbers = holds('numbers')
export const names = holds('names')
export const stops = holds('stops')
export const focus = holds('focus')
export const modes = holds('modes')
export const panels = holds('panels')
export const urls = holds('urls')
export const undo = holds('undo')
export const empty = holds('empty')
export const step = holds('step')
export const leave = holds('leave')
export const escape = holds('escape')
export const takes = holds('takes')
export const modal = holds('modal')
export const closes = holds('closes')
export const preview = holds('preview')
export const menu = holds('menu')
export const locked = holds('locked')
export const disabled = holds('disabled')
export const commands = holds('commands')
export const scope = holds('scope')
export const reopen = holds('reopen')
export const reload = holds('reload')
export const growth = holds('growth')

export const all = weighted([
  [2, user],
  [1, proof],
])
