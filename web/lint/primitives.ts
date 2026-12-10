import { defineRule } from 'vite-plus/lint/plugins'

const ROLES = new Set(['tablist', 'listbox', 'radiogroup', 'menu'])

export default defineRule({
  create: (context) => ({
    JSXAttribute: (node) => {
      const v = node.value
      if (node.name.type === 'JSXIdentifier' && node.name.name === 'role' && v?.type === 'Literal' && ROLES.has(v.value))
        context.report({ node, message: `Use Tabs, Listbox, RadioGroup or Menu from controls.tsx instead of role="${v.value}".` })
    },
  }),
})
