import type { Format } from './Preflight'

export function exportTarget(title: string, format: Format, pages: number[], pageCount: number) {
  const kind = format === 'zip' ? 'package' : format.toUpperCase()
  const image = format === 'png' || format === 'jpeg'
  const zipped = image && pages.length > 1
  const ext = zipped ? 'zip' : format === 'jpeg' ? 'jpg' : format
  const type = image && !zipped ? `image/${format}` : `application/${ext}`
  const [page] = pages
  const file = image && !zipped && page !== undefined && pageCount > 1 ? `${title}-${page + 1}.${ext}` : `${title}.${ext}`
  const done = `Exported ${zipped ? `${pages.length} pages as ${file}` : file}.`
  return { kind, image, file, type, done }
}

export type Pasted = { kind: 'clip'; clip: string } | { kind: 'images'; images: File[] } | { kind: 'text'; text: string } | { kind: 'own' }

export function pasted(clip: string, files: File[], plain: string, copied: string | null): Pasted {
  const images = files.filter((f) => f.type === 'image/png' || f.type === 'image/jpeg')
  const text = plain.replace(/\r\n?/g, '\n')
  if (clip) return { kind: 'clip', clip }
  if (images.length) return { kind: 'images', images }
  if (text.trim() && text !== copied) return { kind: 'text', text }
  return { kind: 'own' }
}
