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

Browser (`PERF=1 PAGES=32 ./check e2e e2e/perf.spec.ts`), paint in ms per step on 32 pages in
an RGB view, 2026-12-14, Canvas 2D (#339) against CanvasKit before it:

| step       | Canvas 2D | CanvasKit |
| ---------- | --------- | --------- |
| dragStep   | 4.2       | 7.8       |
| keystroke  | 4.3       | 8.4       |
| pan        | 1.3       | 6.2       |
| pageSwitch | 4.5       | 16.8      |

The CMYK preview draws its two plates and converts them with WebGL 2 in `proofWorker.ts`. The 2D
and WebGL contexts wait for each other, which blocked the main thread 70 ms per redraw on a GPU.
The worker gets the plate display lists with each job and asks for the glyphs and images it lacks.
Until a proof arrives, the last one is shown scaled to the view. On a GPU (`--use-angle=gl`, 8 pages)
the main thread paints 3–7 ms a step against 5 with CanvasKit, and a proof arrives after 150–165 ms
against 82–115. Under SwiftShader, which the perf project uses, a proof takes about 500 ms.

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

Engine WASM, 2026-12-14: lean 9.66 MB, 3.82 MB gzip; io 5.88 MB, 2.25 MB gzip. The lean one
holds the document and renders first; the io one (`--features worker`) holds no document: the
lean engine hands it print jobs (`wire::Job`: the print ops of the pages with their fonts'
instances and images by hash), and it hands back PDF, PNG, inks, packages and imported sheets,
which the lean engine builds into a file. `warm` and the service worker fetch the io module after
the lean one, so a first visit moves 6.1 MB gzip, against 8.0 MB with CanvasKit on 2026-12-12
and 10.5 MB on 2026-11-21, when the io module was a full second engine (12.75 MB, 5.06 MB gzip). Hyphenation patterns
(`web/src/hyph`, 320 KB for six languages) load per language when a paragraph needs them. The
budgets in `check` are a regression gate, not a target: each is the size measured plus 3 %,
rounded up to 10 kB. A change that grows past one sets it to the new size plus 3 % and updates
these numbers.

`wasm-opt -O1` instead of `-O`, 2026-12-25: lean 10.31 MB, 3.92 MB gzip (from 9.94 and 3.92); io
7.29 MB, 2.63 MB gzip (from 6.93 and 2.68). It takes a quarter of the time and the lean module runs
faster in Node: `sample()` 34 ms instead of 76, `save` of the booklet 4 instead of 8.

Start, 2026-12-13, after #353 and #363 (`bench_start` native release; `tools/wasm-start` lean
WASM in Node, 5 runs): a blank document on a fresh thread takes 1.3 ms natively, the colour
transforms 9.2 ms and only for CMYK, the sample 10.4 ms. In WASM, compile and instantiate take
22–28 ms, `new Engine()` 31–45 ms (113–124 ms before #353), the first `sample()` 46–76 ms and a
second 14–28 ms. A CPU profile of `new Engine()` with names finds no engine function over 1.5 ms
self time; the rest of the gap to native is V8 compiling each function on its first call.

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

- FOGRA51 LUTs built at build time: about 250 KB more WASM for 9 ms natively, once per CMYK
  document; RGB documents no longer build any transform.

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
- LTO (2026-12-25): Cargo leaves it out while the crate is also an `rlib`. As a `cdylib` alone the lean
  module gets 0.13 MB larger with fat LTO and 1.3 MB with thin (16 codegen units).
- 16 codegen units: 2 % larger and no faster to build on the 4 threads of a CI runner.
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
- harfrust 0.16.2, read-fonts 0.47 and hayro-interpret 0.10 (#343, #182), ported on
  2026-12-13: lean 9.65 → 9.86 MB (+99 kB gzip), io 6.20 → 6.32 MB (+60 kB gzip), keystroke on
  32 pages 2.6–3.2 ms either way. Since #362 the io module holds no harfrust, so there was no
  third read-fonts left to drop, and krilla still pins skrifa 0.42 and read-fonts 0.39. Worth
  another look once krilla moves to skrifa 0.50.
- A document store of our own instead of Loro (#340): Loro is 2.5 of 11.3 MB of code in the
  lean module before wasm-opt (loro_internal 1.84, generic_btree 0.32, loro_common 0.19,
  loro_delta 0.09), roughly 0.6–0.8 MB gzip once a store of our own is counted, and
  `LoroMap::get` is about a quarter of a 1.2 ms `SetFrame`. The engine uses `TreeID` at 226
  places, rich text with expand rules, undo with merge intervals, checkouts and `revert_to`
  for the history, and update sync for autosave and the worker; a store with all of that and an
  importer for every `.satz` is a rewrite of the 15,600 lines in `engine/src/doc` for under
  10 % of a first visit and no edit above 5 ms.
- `Doc::batch` for the start sample: no change (26–40 ms either way).
- Earlier: `use_profile` hash, snapshot JSON formatter, `run_text` only for
  the PDF.
