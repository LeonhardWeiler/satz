import { chromium, type Page } from '@playwright/test'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { availableParallelism, freemem, tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { build, preview } from 'vite'
import type * as survey from './survey.ts'
import type { Act, Todo } from './survey.ts'

declare const every: typeof survey

const WALK = 60
const TRIES = 3
const SLOW = 60_000
const NAMES: Record<string, string> = { Ctrl: 'Control', Del: 'Delete', PgDn: 'PageDown', PgUp: 'PageUp' }
const keys = [...readFileSync('src/commands.ts', 'utf8').matchAll(/keys: '([^']+)'/g)]
  .map(([, k]) => k!)
  .filter((k) => !/^Ctrl (Shift |Alt )?[OS]$/.test(k))
  .map((k) =>
    k
      .replace(/[^ ]+/g, (k) => NAMES[k] ?? k)
      .replace(/[A-Z]$/, (k) => k.toLowerCase())
      .replaceAll(' ', '+')
      .replace(/\+\+$/, '++'),
  )

const replay = process.argv[2] === 'replay' ? (JSON.parse(readFileSync(process.argv[3]!, 'utf8')) as Todo[]) : undefined
const end = Date.now() + Number(process.env.MINUTES ?? Infinity) * 60_000
const count = replay ? 1 : Number(process.env.WORKERS ?? Math.max(1, Math.min(Math.floor(availableParallelism() / 2), Math.floor(freemem() / 1e9))))
const traces = process.env.TRACES ?? mkdtempSync(join(tmpdir(), 'satz-every-'))
mkdirSync(traces, { recursive: true })

const built = await build({ configFile: false, logLevel: 'silent', build: { write: false, minify: false, lib: { entry: 'rules/survey.ts', formats: ['iife'], name: 'every' } } })
const chunk = [built].flat()[0]
if (!chunk || !('output' in chunk)) throw new Error('the survey was not built')
const script = `${chunk.output[0].code}\nglobalThis.every = every`
const port = Number(process.env.PORT)
const server = await preview({ preview: { port, strictPort: true }, logLevel: 'silent' })

const done = new Set<string>()
const taken = new Set<string>()
const hidden = new Set<string>()
const at = new Map<string, Map<string, Todo>>()
const edges = new Map<string, Map<string, string>>()
const ways = new Map<string, Todo[]>()
const tries = new Map<string, number>()
const faults = new Map<string, { fault: string; trace: string; path: string[] }>()
let steps = 0

const saved = join(traces, 'state.json')
const save = () => {
  const all = new Map([...at.values()].flatMap((todo) => [...todo]))
  const ids = new Map([...all.keys()].map((pair, i) => [pair, i]))
  const some = (pairs: Iterable<string>) => [...pairs].flatMap((p) => ids.get(p) ?? [])
  const to = new Map<Todo[], string[]>()
  for (const [pair, way] of ways) to.set(way, [...(to.get(way) ?? []), pair])
  writeFileSync(
    `${saved}.new`,
    JSON.stringify({
      todos: [...all.values()],
      done: some(done),
      hidden: some(hidden),
      at: [...at].map(([state, todo]) => [state, some(todo.keys())]),
      edges: [...edges].map(([state, to]) => [state, [...to].flatMap(([pair, next]) => (ids.has(pair) ? [[ids.get(pair), next]] : []))]),
      ways: [...to].map(([way, pairs]) => [some(pairs), some(way.map((t) => t.pair)).map((i, k) => (way[k]!.again ? ~i : i))]),
      tries: [...tries],
      faults: [...faults],
      steps,
    }),
  )
  renameSync(`${saved}.new`, saved)
}
if (!replay && existsSync(saved)) {
  type Saved = {
    todos: Todo[]
    done: number[]
    hidden: number[]
    at: [string, number[]][]
    edges: [string, [number, string][]][]
    ways: [number[], number[]][]
    tries?: [string, number][]
    faults: [string, { fault: string; trace: string; path: string[] }][]
    steps: number
  }
  const s = JSON.parse(readFileSync(saved, 'utf8')) as Saved
  const todo = (i: number) => s.todos[i]!
  for (const i of s.done) done.add(todo(i).pair)
  for (const i of s.hidden) hidden.add(todo(i).pair)
  for (const [state, all] of s.at) at.set(state, new Map(all.map((i) => [todo(i).pair, todo(i)])))
  for (const [state, to] of s.edges) edges.set(state, new Map(to.map(([i, next]) => [todo(i).pair, next])))
  for (const [to, ids] of s.ways) {
    const way = ids.map((i) => ({ ...todo(i < 0 ? ~i : i), again: i < 0 }))
    for (const i of to) ways.set(todo(i).pair, way)
  }
  for (const t of s.tries ?? []) tries.set(...t)
  for (const f of s.faults) faults.set(...f)
  steps = s.steps
}

const covered = new Set<string>()
const wanted = (state: string, { pair }: Todo) => !done.has(pair) && !taken.has(pair) && !covered.has(`${state} :: ${pair}`)
const open = (state: string) => [...(at.get(state)?.values() ?? [])].some((t) => wanted(state, t))
const tried = (key: string) => (tries.get(key) ?? 0) >= TRIES
const miss = (key: string) => void tries.set(key, (tries.get(key) ?? 0) + 1)

function route(from: string) {
  const back = new Map<string, [string, string] | null>([[from, null]])
  for (const state of back.keys()) {
    if (state !== from && open(state) && !tried(`to ${state}`)) {
      const path: string[] = []
      for (let s = state; back.get(s); s = back.get(s)![0]) path.unshift(back.get(s)![1])
      return { state, path }
    }
    for (const [pair, to] of edges.get(state) ?? []) if (!back.has(to)) back.set(to, [state, pair])
  }
}

function farther() {
  const all = [...at.values()].flatMap((todo) => [...todo.values()]).filter((t) => ways.has(t.pair) && !taken.has(t.pair) && !tried(t.pair))
  const cost = (t: Todo) => (tries.get(t.pair) ?? 0) * 1e6 + ways.get(t.pair)!.length
  const next = all.reduce<Todo | undefined>((a, b) => (a && cost(a) <= cost(b) ? a : b), undefined)
  if (next) miss(next.pair)
  return next && [...ways.get(next.pair)!, next]
}

async function perform(page: Page, act: Todo) {
  const spot = await page.evaluate((pair) => every.aim(pair), act.pair)
  const { how, text = '' } = act
  if (how === 'key') return page.keyboard.press(text)
  if (how === 'paste') return page.evaluate((text) => every.paste(text), text)
  if (how === 'out') return page.evaluate(() => every.out())
  if (!spot) return true
  const { x, y } = spot
  if (how === 'click') return page.mouse.click(x, y)
  if (how === 'double') return page.mouse.dblclick(x, y)
  if (how === 'right') return page.mouse.click(x, y, { button: 'right' })
  if (how === 'shift' || how === 'alt') await page.keyboard.down(how === 'shift' ? 'Shift' : 'Alt')
  await page.mouse.move(x, y)
  await page.mouse.down()
  if (how === 'drag' || how === 'alt') await page.mouse.move(x + 34, y + 27, { steps: 4 })
  await page.mouse.up()
  if (how === 'shift' || how === 'alt') await page.keyboard.up(how === 'shift' ? 'Shift' : 'Alt')
  if (how === 'fill' || how === 'escape') {
    await page.keyboard.press('Control+a')
    await (text ? page.keyboard.insertText(text) : page.keyboard.press('Delete'))
    await page.keyboard.press(how === 'fill' ? 'Enter' : 'Escape')
  }
  if (how === 'leave') await page.evaluate(() => (document.activeElement as HTMLElement).blur())
}

async function fresh() {
  const browser = await chromium.launch({ args: ['--disable-gpu', '--disable-gpu-compositing'] })
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, reducedMotion: 'reduce', serviceWorkers: 'block', permissions: ['clipboard-read', 'clipboard-write'] })
  const page = await context.newPage()
  page.setDefaultTimeout(SLOW)
  const errors: string[] = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (m) => m.type() === 'error' && !/Failed to load resource|WebSocket/.test(m.text()) && errors.push(m.text()))
  page.on('dialog', (d) => void d.accept())
  page.on('filechooser', () => {})
  context.on('page', (p) => void p.close())
  await page.addInitScript(script)
  await page.addInitScript(() => {
    const given = () => Promise.reject(new DOMException('', 'AbortError'))
    Object.assign(window, { showOpenFilePicker: given, showSaveFilePicker: given })
  })
  await page.goto(`http://localhost:${port}`)
  await page.getByRole('dialog', { name: 'Projects' }).getByRole('button', { name: 'Sample' }).click()
  await page.waitForFunction(() => every.ready())
  return { page, errors, browser }
}

const within = <T>(work: Promise<T>) => {
  let timer: NodeJS.Timeout
  return Promise.race([work, new Promise<never>((_, no) => (timer = setTimeout(() => no(new Error(`the page hangs for ${SLOW / 1000} seconds`)), SLOW)))]).finally(() => clearTimeout(timer))
}

function note(state: string, todo: Todo[], path: Todo[]) {
  const known = at.get(state) ?? new Map<string, Todo>()
  at.set(state, known)
  const here = [...path]
  for (const t of todo) {
    known.set(t.pair, t)
    if (wanted(state, t) && here.length < (ways.get(t.pair)?.length ?? Infinity)) ways.set(t.pair, here)
  }
}

async function walk(way: Todo[]) {
  const { page, errors, browser } = await fresh()
  const path: Todo[] = []
  let on = true
  let goal: { state: string; path: string[] } | undefined
  try {
    while (path.length < way.length + WALK && Date.now() < end) {
      const { state, todo } = await within(page.evaluate((keys) => every.survey(keys), keys))
      note(state, todo, path)
      let act = replay ? way[path.length] : (todo.find((t) => t.pair === way[path.length]?.pair) ?? todo.find((t) => wanted(state, t)))
      if (!act) {
        if (replay) return
        if (goal && !goal.path.length) {
          miss(`to ${goal.state}`)
          goal = undefined
        }
        goal ??= route(state)
        if (!goal) return
        const pair = goal.path.shift()
        act = todo.find((t) => t.pair === pair)
        if (!act) {
          miss(`to ${goal.state}`)
          goal = undefined
          if (pair) edges.get(state)?.delete(pair)
          continue
        }
      } else goal = undefined
      taken.add(act.pair)
      on &&= act.pair === way[path.length]?.pair
      const again = (on ? way[path.length]!.again : undefined) ?? done.has(act.pair)
      path.push({ ...act, again })
      steps++
      const found: Record<string, string> = {}
      try {
        if ((await within(perform(page, act))) === true) {
          covered.add(`${state} :: ${act.pair}`)
          if (!done.has(act.pair)) hidden.add(act.pair)
          ways.delete(act.pair)
          taken.delete(act.pair)
          continue
        }
        await within(page.evaluate(() => every.settled()))
        const next = await within(page.evaluate((keys) => every.survey(keys), keys))
        note(next.state, next.todo, [...path.slice(0, -1), { ...act, again: true }])
        const to = edges.get(state) ?? new Map<string, string>()
        edges.set(state, to.set(act.pair, next.state))
        Object.assign(found, await within(page.evaluate(([act, again]) => every.verdict(act as Act, again as boolean), [act, again])))
      } catch (e) {
        found.running = (e as Error).message.split('\n')[0]!
      }
      if (errors.length) found.errors = errors.splice(0).join('\n')
      if (!done.has(act.pair)) tries.delete(`to ${state}`)
      done.add(act.pair)
      hidden.delete(act.pair)
      ways.delete(act.pair)
      taken.delete(act.pair)
      for (const [rule, fault] of Object.entries(found)) {
        const id = `${rule}: ${act.pair}`
        if (replay) console.log(`${path.length}. ${id}\n  ${fault.slice(0, 600)}`)
        if (faults.has(id)) continue
        const trace = join(traces, `${faults.size + 1}.json`)
        writeFileSync(trace, JSON.stringify(path))
        faults.set(id, { fault, trace, path: path.slice(-6).map((t) => t.pair) })
      }
      if (found.running || found.shown || found.busy) return
    }
  } finally {
    await browser.close()
  }
}

const left = () => [...at].flatMap(([state, todo]) => [...todo.keys()].filter((p) => !done.has(p) && !hidden.has(p)).map((p) => `${state} :: ${p}`))
const began = Date.now()
const unreached = () => [...new Set(left().map((l) => l.split(' :: ')[1]!))]
const told = ([id, { fault, trace, path }]: [string, { fault: string; trace: string; path: string[] }]) => `${id}\n  ${[...fault].slice(0, 500).join('')}\n  replay ${basename(trace)}\n  ${path.join('\n  ')}`
const report = () => {
  const broken: Record<string, string> = {}
  for (const f of faults) broken[f[0].split(':')[0]!] ??= told(f)
  writeFileSync(join(traces, 'report.json'), JSON.stringify({ broken, faults: Object.fromEntries(faults), unreached: unreached(), hidden: [...hidden], states: [...at.keys()] }, null, 1))
  console.log(`${Math.round((Date.now() - began) / 1000)} s: ${done.size} tried in ${at.size} states, ${unreached().length} open, ${faults.size} faults, ${steps} steps`)
}
const clock = setInterval(() => {
  report()
  if (!replay) save()
}, 30_000)
const running = new Set<Promise<void>>()
for (let started = 0; ; started++) {
  const way = Date.now() >= end || running.size === count ? undefined : started < count ? (replay ?? []) : replay ? undefined : farther()
  if (way) {
    const walking = walk(way).finally(() => running.delete(walking))
    running.add(walking)
  } else if (running.size) await Promise.race(running)
  else break
}
clearInterval(clock)
await server.close()
report()
if (!replay) save()
for (const f of faults) console.log(`\nbroken: ${told(f)}`)
console.log(`\n${unreached().length} seen but not reached again, ${hidden.size} covered, all in ${traces}/report.json`)
process.exitCode = faults.size ? 1 : 0
