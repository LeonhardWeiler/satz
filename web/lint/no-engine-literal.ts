import { readFileSync } from 'node:fs'
import { defineRule } from 'vite-plus/lint/plugins'

const parse = (v: string): number | string | null => {
  try {
    return JSON.parse(v) as number | string
  } catch {
    return null
  }
}
const values = [...readFileSync(new URL('../src/types.ts', import.meta.url), 'utf8').matchAll(/^export const (\w+) = (-?[\d.]+|"[^"]*")$/gm)].map(([, name, v]) => [name, parse(v!)] as const).filter(([, v]) => v !== null)
const named = (v: unknown) => values.find(([, w]) => w === v)?.[0]
const message = (name: string) => `Import ${name} from types.ts; the engine decides this value.`

export default defineRule({
  create: (context) => ({
    Literal(node) {
      const name = named(node.value)
      if (!name) return
      const p = node.parent
      if (typeof node.value === 'string' || (p.type === 'BinaryExpression' && (p.operator === '*' || p.operator === '/'))) context.report({ node, message: message(name) })
    },
  }),
})
