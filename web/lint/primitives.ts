import { defineRule } from 'vite-plus/lint/plugins'

const ROLES = new Set(['tablist', 'listbox', 'radiogroup', 'menu'])

export default defineRule({
  create: (context) => ({
    JSXAttribute: (node) => {
      const v = node.value
      if (node.name.type === 'JSXIdentifier' && node.name.name === 'role' && v?.type === 'Literal' && ROLES.has(v.value))
        context.report({ node, message: `Use Tabs, Listbox, RadioGroup or Menu from controls.tsx instead of role="${v.value}".` })
    },
    JSXOpeningElement: (node) => {
      if (node.name.type !== 'JSXIdentifier') return
      if (node.name.name === 'button') context.report({ node, message: 'Use Button from controls.tsx instead of <button>.' })
      const checkbox = node.attributes.some((a) => a.type === 'JSXAttribute' && a.name.name === 'type' && a.value?.type === 'Literal' && a.value.value === 'checkbox')
      if (node.name.name === 'input' && checkbox) context.report({ node, message: 'Use Check from controls.tsx instead of <input type="checkbox">.' })
    },
  }),
})
