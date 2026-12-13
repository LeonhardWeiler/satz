# Performance

Native release bench (`engine/src/doc/bench.rs`), median ms, 2026-11-05:

| pages | set_frame | keystroke | json | save |
| ----- | --------- | --------- | ---- | ---- |
| 1     | 0.46      | 0.66      | 0.14 | 0.95 |
| 8     | 0.49      | 1.08      | 1.05 | 1.88 |
| 32    | 0.56      | 1.36      | 4.21 | 5.44 |

PDF of 1 page 31 ms (1075 ms for 32 pages and 47 ms for 1 on 2026-10-07). Inks 15.6 ms at
36 ppi, 31.1 ms at 72 ppi (86 and 289 ms on 2026-10-07). `Doc::load` of 32 pages 121 ms,
`finish` 78 ms of it.

Browser (`PERF=1 PAGES=32 ./check e2e e2e/perf.spec.ts`), ms per step on 32 pages:

| step      | apply | snapshot | paint |
| --------- | ----- | -------- | ----- |
| dragStep  | 2.3   | 0.6      | 6.6   |
| keystroke | 4.1   | 0.7      | 6.9   |
| pan       | 0     | 0        | 5.0   |

Native release bench on 2026-12-12, another machine than the numbers above, after #352, #354
and #357 (median ms):

| pages | set_frame | keystroke | json  | save  |
| ----- | --------- | --------- | ----- | ----- |
| 1     | 1.00      | 1.42      | 0.24  | 10.85 |
| 8     | 1.05      | 2.50      | 1.98  | 12.31 |
| 32    | 1.20      | 4.26      | 11.30 | 59.92 |

On that machine the same bench before those three gave 4.69 ms `set_frame` and 8.81 ms
`keystroke` on 32 pages; `Doc::load` of 32 pages went from 479 to 221 ms. `save` is slower than
in November because files hold the state only (`ExportMode::state_only`), which costs 17 ms of
the 32-page save against 2 ms for a snapshot. An import of a PDF page with 400 shapes takes
69 ms (2459 ms before #355).

CanvasKit is an own build (`canvaskit.nix`): 3.93 MB, 1.53 MB gzip, 1.16 MB Brotli; the npm build
was 7.32 MB, 2.94 MB gzip.

Engine WASM, 2026-12-12: lean 9.59 MB, 3.86 MB gzip; io 6.20 MB, 2.60 MB gzip. The lean one
holds the document and renders first; the io one (`--features worker`) holds no document: the
lean engine hands it print jobs (`wire::Job`: the print ops of the pages with their fonts'
instances and images by hash), and it hands back PDF, PNG, inks, packages and imported sheets,
which the lean engine builds into a file. `warm` and the service worker fetch the io module after
the lean one, so a first visit moves 8.0 MB gzip with CanvasKit, against 10.5 MB on 2026-11-21,
when the io module was a full second engine (12.75 MB, 5.06 MB gzip). Hyphenation patterns
(`web/src/hyph`, 320 KB for six languages) load per language when a paragraph needs them. The
budgets in `check` are a regression gate, not a target: each is the size measured plus 3 %,
rounded up to 10 kB. A change that grows past one sets it to the new size plus 3 % and updates
these numbers.

Opening, 2026-12-13 (#348): `Engine.load` lays out the masters and the first 4 pages; the
other pages go into the snapshot as `pending` pages without layers, and `Engine.settle(ms)`
lays them out from an idle loop in the editor, a story set on from its last frame. Every other
engine call except drawing, hit testing and hyphenation patterns lays out the rest first, and
find and the preflight do so before they run. `check_file` reads a node's kind and frame from the
value it checks instead of decoding the node a second time. `heavy`, median ms:

| pages | `Doc::load` before | `Doc::open` | lean WASM before | lean WASM after | browser to first paint before | after |
| ----- | ------------------ | ----------- | ---------------- | --------------- | ----------------------------- | ----- |
| 32    | 157                | 56          | 130 + 15 snapshot | 56 + 2         | 960–1056                      | 785–887 |
| 128   | 667                | 231         | 570–690 + 70     | 186–211 + 2     | 1448–1756                     | 993–1034 |

The rest of 128 pages takes 600–750 ms in WASM in steps of at most 16 ms. What `Doc::open`
still spends per page is the Loro import and `check_file`, which checks every page before the
document opens.

Measured and not done:

- Optimistic typing and drag: at most 3 of ~10 ms per step, and it needs a second copy of
  position and text logic in TS.
- Virtualized or memoized layers tree: 0.24 ms per drag step.
- Snapping with sorted lines and binary search: snapping takes 0.4 ms per step.
- Canvas: overlay SVG 0.05 ms, pan paints in 5 ms; tiles, idle rendering, blur caches and
  a shared picture cache are rewrites without a bottleneck.
- Raster: blur of alpha only, integer offsets, downsampled sigmas and a raster cache by
  hash; the heavy document has no shadows and rasterizing runs in the worker.
- Inks per dirty rect and an N-channel blitter: inks run in the worker in 31 ms.
- PDF fonts: krilla always subsets. Image encoding in workers: images are encoded once.
- `wasm-opt -O3` and `talc`: no change beyond noise, +57 and +63 KB WASM.
- Font and FOGRA51 out of the WASM: 0.5 of 9.2 MB, both needed at start or for CMYK.
- Full engine only: 3.9 MB gzip less on a first visit, but the first render waits 1.2 MB
  gzip longer.
- Cached compiled module: the browser caches the streamed WASM compile.
- Stored snapshot: load spends its time in `finish`, which the snapshot does not replace.
- Large rebuilds (`u32` handles, memoized queries, typed arena, threads, render worker,
  WebGPU inks): the largest step costs 4 ms in the engine.
- `regex` without `\p{…}` classes (`unicode-perl` and `unicode-case` only): 227 KB less WASM
  but 25 KB Brotli, and user patterns with `\p{…}` would fail (#342).
- One read-fonts version: krilla pins skrifa 0.42, so lean keeps two versions; io would drop
  one with harfrust 0.16 and hayro 0.10, which needs a port to harfrust's new API (#343).
- `Doc::batch` for the start sample: no change (26–40 ms either way).
- Earlier: `use_profile` hash, snapshot JSON formatter, `run_text` only for
  the PDF.
