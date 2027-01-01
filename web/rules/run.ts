import { execFile, spawn } from 'node:child_process'
import { globSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { availableParallelism, freemem, tmpdir } from 'node:os'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { preview } from 'vite'
import { RULES } from './page.ts'

type Seen = { met: Record<string, number>; faults: Record<string, string>; notice: string | null }
type Line = { metadata?: { action: unknown; snapshots: { value: unknown }[] | null; violations: { name: string }[] | null } }

const [first = '60', ...rest] = process.argv.slice(2)
const replay = first === 'replay' ? rest[0] : undefined
const seconds = replay ? 0 : Number(first)
if (!(seconds > 0) && !replay) throw new Error('usage: ./check rules [seconds] or ./check rules replay TRACE')
const count = replay ? 1 : Math.max(1, Math.min(4, Math.floor(availableParallelism() / 2), Math.floor(freemem() / 1e9)))
const out = process.env.TRACES ?? mkdtempSync(join(tmpdir(), 'satz-rules-'))
mkdirSync(out, { recursive: true })

const port = Number(process.env.PORT)
const server = await preview({ preview: { port, strictPort: true }, logLevel: 'silent' })
const CHROME = `${globSync(`${process.env.PLAYWRIGHT_BROWSERS_PATH}/chromium_headless_shell-*`)[0]}/chrome-headless-shell-linux64/chrome-headless-shell`
const options = ['--chrome-variant', 'headless-shell', '--no-sandbox', '--no-screenshots', '--width', '1280', '--height', '800', '--output-path-overwrite']

const runs = await Promise.all(
  Array.from({ length: count }, async (_, i) => {
    const trace = join(out, replay ? 'replay.trace' : `${i + 1}.trace`)
    const log: string[] = []
    const run = spawn('bombadil', ['browser', 'test', `http://localhost:${port}`, 'rules/rules.ts', ...options, '--output-path', trace, ...(replay ? ['--reproduce', replay] : ['--time-limit', `${seconds}s`])], { env: { ...process.env, CHROME } })
    for (const stream of [run.stdout, run.stderr]) stream.on('data', (d: Buffer) => log.push(d.toString()))
    const code = await new Promise<number | null>((done) => run.on('close', done))
    if (code !== 0 && code !== 2) return { trace, lines: [], failed: log.join('').trim().slice(-1000) }
    const { stdout } = await promisify(execFile)('bombadil', ['trace', trace, '--json'], { maxBuffer: 2 ** 31 - 1 })
    return {
      trace,
      lines: stdout
        .trim()
        .split('\n')
        .map((l) => JSON.parse(l) as Line),
      failed: null,
    }
  }),
)
await server.close()

const met = Object.fromEntries(RULES.map((r) => [r, 0]))
const broken = new Map<string, string>()
let states = 0
for (const { trace, lines, failed } of runs) {
  if (failed !== null) broken.set('bombadil', `${failed}\n  ${trace}`)
  for (const [at, { metadata }] of lines.entries()) {
    if (!metadata) continue
    states++
    const seen = metadata.snapshots?.map((s) => s.value).find((v): v is Seen => !!v && typeof v === 'object' && 'faults' in v)
    for (const [rule, n] of Object.entries(seen?.met ?? {})) met[rule]! += n
    for (const { name } of metadata.violations ?? []) {
      const fault = seen?.faults[name] ?? (name === 'running' ? seen?.notice : undefined) ?? 'see the trace'
      if (!broken.has(name)) broken.set(name, `${fault}\n  at state ${at} of ${trace}\n  after ${JSON.stringify(metadata.action)}`)
    }
  }
}
const never = replay ? [] : RULES.filter((r) => !met[r])
console.log(`${states} states in ${count} browsers, traces in ${out}`)
console.log(
  Object.entries(met)
    .map(([rule, n]) => `${rule} ${n}`)
    .join(', '),
)
for (const [rule, text] of broken) console.log(`\nbroken: ${rule}\n  ${text}`)
if (never.length) console.log(`\nnever applied, so nothing is known about: ${never.join(', ')}`)
writeFileSync(join(out, 'report.json'), JSON.stringify({ broken: Object.fromEntries(broken), never, met, states }))
process.exitCode = broken.size || never.length ? 1 : 0
