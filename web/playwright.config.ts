import { defineConfig, devices } from '@playwright/test'
import os from 'node:os'
import { mkdtempSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import seconds from './e2e/seconds.json' with { type: 'json' }

const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !['WAYLAND_DISPLAY', 'DISPLAY', 'LD_LIBRARY_PATH'].includes(k))) as Record<string, string>

const port = process.env.PORT ?? '4173'
const url = `http://localhost:${port}/`
const relay = process.env.RELAY ?? '4180'

const chrome = (args: string[]) => ({ ...devices['Desktop Chrome'], launchOptions: { env, args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', ...args] } })

const chromium = readdirSync(join(import.meta.dirname, 'e2e'))
  .filter((f) => f.endsWith('.spec.ts') && f !== 'perf.spec.ts')
  .map((f) => `chromium/${f}`)
const firefox = ['file', 'offline', 'start', 'webgl'].map((f) => `firefox/${f}.spec.ts`)

function shard(spec: string) {
  const [index = 1, count = 1] = spec.split('/').map(Number)
  const known: Record<string, number> = seconds
  const mean = Object.values(known).reduce((a, b) => a + b, 0) / Object.keys(known).length
  const weight = (f: string) => known[f] ?? mean
  const load = Array<number>(count).fill(0)
  const mine: string[] = []
  for (const f of [...chromium, ...firefox].sort((a, b) => weight(b) - weight(a) || a.localeCompare(b))) {
    const least = load.indexOf(Math.min(...load))
    load[least]! += weight(f)
    if (least === index - 1) mine.push(f)
  }
  return mine
}

const mine = process.env.SHARD ? shard(process.env.SHARD) : [...chromium, ...firefox]
const specs = (browser: string) => mine.filter((f) => f.startsWith(browser)).map((f) => f.slice(browser.length))

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  workers: process.env.CI ? 2 : Math.max(1, Math.min(os.availableParallelism() / 2, Math.floor(os.freemem() / 1.5e9))),
  timeout: 60_000,
  expect: { timeout: 15_000 },
  retries: 0,
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: { baseURL: url, colorScheme: 'dark', serviceWorkers: 'block', trace: 'retain-on-first-failure', contextOptions: { reducedMotion: 'reduce' } },
  projects: [
    { name: 'chromium', use: chrome(['--disable-gpu', '--disable-gpu-compositing']), testMatch: specs('chromium/') },
    { name: 'firefox', use: { ...devices['Desktop Firefox'], launchOptions: { env } }, testMatch: specs('firefox/') },
    { name: 'perf', use: chrome([]), testMatch: 'perf.spec.ts', timeout: 600_000 },
  ],
  webServer: [
    { command: `pnpm preview --port ${port} --strictPort`, url, env: { RELAY: relay } },
    { command: `../relay/target/x86_64-unknown-linux-musl/release/relay 127.0.0.1:${relay} ${mkdtempSync(join(os.tmpdir(), 'satz-relay-'))}`, port: Number(relay) },
  ],
})
