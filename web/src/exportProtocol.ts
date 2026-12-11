export type Preview = { pages: string[]; ppi: number; on: number; limit: number; over: boolean; gamut: boolean }
export type Out = { pages: number[]; title: string } & ({ type: 'application/pdf' | 'application/zip' } | { type: 'image/png' | 'image/jpeg'; ppi: number })
type Source = { bytes: Uint8Array; name: string }
export type Sheet = { page: string; width: number; height: number; image: Uint8Array; coverage: Float32Array }
export type Previewed = { ppi: number; sheets: Sheet[]; spots: string[]; max: number[]; highest: number }

export type Task = { kind: 'preview'; preview: Preview } | { kind: 'out'; out: Out } | { kind: 'source'; source: Source }
export type Replies = { preview: Previewed; out: { file: Uint8Array }; source: { file: Uint8Array } }
export type Request = Task & { doc: Uint8Array | null; fonts: Uint8Array[]; images: Uint8Array[] }
export type Reply = Replies[Task['kind']] | { error: string }
