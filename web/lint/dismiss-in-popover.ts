import { defineRule } from 'vite-plus/lint/plugins'

const message = 'A popover closes on an outside pointer through onClose of Popover.'

export default defineRule({
  create: (context) => ({
    CallExpression: (node) => {
      const [type] = node.arguments
      if (type?.type !== 'Literal' || type.value !== 'pointerdown') return
      const c = node.callee
      if (
        c.type === 'Identifier'
          ? c.name === 'addEventListener'
          : c.type === 'MemberExpression' && c.object.type === 'Identifier' && ['document', 'window'].includes(c.object.name) && c.property.type === 'Identifier' && c.property.name === 'addEventListener'
      )
        context.report({ node, message })
    },
  }),
})
