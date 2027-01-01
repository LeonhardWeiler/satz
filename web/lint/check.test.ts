import { spawnSync } from 'node:child_process'
import { expect, test } from 'vite-plus/test'

test('check refuses a stage it does not know', () => {
  const { status, stderr } = spawnSync('../check', ['biuld'], { encoding: 'utf8' })
  expect([status, stderr.slice(0, 20)]).toEqual([2, 'unknown stage: biuld'])
})
