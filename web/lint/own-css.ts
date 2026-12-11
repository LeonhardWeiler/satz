import { defineRule } from 'vite-plus/lint/plugins'

export default defineRule({
  create: (context) => ({
    ImportDeclaration: (node) => {
      const from = node.source.value
      if (!from.endsWith('.css')) return
      const name = context.filename.replace(/^.*[\\/]/, '').replace(/\.[jt]sx?$/, '')
      const own = name === 'controls' ? ['./index.css', './controls.css'] : [`./${name}.css`]
      if (!own.includes(from)) context.report({ node, message: `A component imports only its own CSS: ${own.join(' or ')}.` })
    },
  }),
})
