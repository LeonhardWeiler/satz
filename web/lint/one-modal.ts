import { defineRule } from 'vite-plus/lint/plugins'

const message = 'Render a modal dialog with Modal from Popover.tsx.'

export default defineRule({
  create: (context) => ({
    JSXOpeningElement: (node) => node.name.type === 'JSXIdentifier' && node.name.name === 'dialog' && context.report({ node, message }),
    MemberExpression: (node) => node.property.type === 'Identifier' && node.property.name === 'showModal' && context.report({ node, message }),
  }),
})
