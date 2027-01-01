import { spawnSync } from 'node:child_process'
import { expect, test } from 'vite-plus/test'

test('check refuses a stage it does not know', () => {
  expect(spawnSync('../check', ['biuld'], { encoding: 'utf8' })).toMatchObject({ status: 2, stderr: expect.stringContaining('unknown stage: biuld') })
})
