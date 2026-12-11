import { defineRule } from 'vite-plus/lint/plugins'
import { called } from './match.ts'

const EVENTS = new Set(['keydown', 'keyup', 'copy', 'cut', 'paste', 'contextmenu'])
const message = 'Global keyboard, clipboard and context menu input goes through the dispatcher in App.tsx (onKey in keys.ts).'

export default defineRule({
  create: (context) => ({
    CallExpression(node) {
      const [first] = node.arguments
      if (first?.type !== 'Literal' || typeof first.value !== 'string' || !EVENTS.has(first.value)) return
      if (called(node.callee, 'addEventListener') && node.callee.type === 'Identifier') return context.report({ node, message })
      if (called(node.callee, 'addEventListener', 'window') || called(node.callee, 'addEventListener', 'document')) context.report({ node, message })
    },
  }),
})
