import { defineRule, type ESTree } from 'vite-plus/lint/plugins'
import { called } from './match.ts'

const message = 'A status or error message ends with a period, or with an ellipsis while it is in progress.'
const ENDS = /(?:\.|…|\?)$/

const texts = (node: ESTree.Node): [ESTree.Node, string][] => {
  if (node.type === 'Literal' && typeof node.value === 'string') return node.value ? [[node, node.value]] : []
  if (node.type === 'TemplateLiteral') return [[node, node.quasis.at(-1)!.value.raw]]
  if (node.type === 'ConditionalExpression') return [...texts(node.consequent), ...texts(node.alternate)]
  return []
}

export default defineRule({
  create: (context) => ({
    CallExpression(node) {
      const arg = called(node.callee, 'notice') ? node.arguments[1] : called(node.callee, 'fail') || called(node.callee, 'say') ? node.arguments[0] : undefined
      if (arg && arg.type !== 'SpreadElement') for (const [n, text] of texts(arg)) if (!ENDS.test(text)) context.report({ node: n, message })
    },
  }),
})
