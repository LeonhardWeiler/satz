import { defineRule } from 'vite-plus/lint/plugins'
import { called } from './match.ts'

const message = 'Wait for a state, not for time; a timeout belongs in playwright.config.ts.'
const retry = 'A flaky test is fixed, not retried.'

export default defineRule({
  create: (context) => ({
    CallExpression(node) {
      const c = node.callee
      if (called(c, 'setTimeout') || called(c, 'waitForTimeout') || called(c, 'slow', 'test')) context.report({ node, message })
    },
    Property(node) {
      const o = node.parent
      if (node.key.type !== 'Identifier' || o.type !== 'ObjectExpression') return
      if (node.key.name === 'retries' && !(node.value.type === 'Literal' && node.value.value === 0)) context.report({ node, message: retry })
      else if (node.key.name === 'timeout' && o.parent.type === 'CallExpression' && o.parent.arguments.includes(o) && !called(o.parent.callee, 'defineConfig')) context.report({ node, message })
    },
  }),
})
