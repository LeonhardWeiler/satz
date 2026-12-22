export type Preview = { pages: string[]; ppi: number; on: number; off: string[]; limit: number; over: boolean; gamut: boolean }
export type Out = { pages: number[]; title: string } & ({ type: 'application/pdf' | 'application/zip' } | { type: 'image/png' | 'image/jpeg'; ppi: number })
type Source = { bytes: Uint8Array; name: string }
export type Sheet = { page: string; width: number; height: number; image: Uint8Array; coverage: Float32Array }
export type Previewed = { ppi: number; sheets: Sheet[]; spots: string[]; max: number[]; highest: number }
export type Printed = { id: string; key: bigint; job: Uint8Array | null }

export type Task = { kind: 'preview'; preview: Preview; printed: Printed[] } | { kind: 'out'; out: Out; jobs: Uint8Array[]; names: string[]; files: Uint8Array[] } | { kind: 'source'; source: Source }
export type Replies = { preview: Previewed; out: { file: Uint8Array }; source: { parts: Uint8Array[]; lost: string[] } }
export type Request = Task & { fonts: [number, Uint8Array][]; images: Uint8Array[]; keep: string[]; profile?: Uint8Array | null }
export type Reply = Replies[Task['kind']] | { error: string }
