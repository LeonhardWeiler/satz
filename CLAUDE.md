# Satz

Rust engine (`engine/`, WASM) owns the Loro document; the React UI (`web/`) sends
`Command`s and reads `Snapshot`s.
`relay/` is the server for shared projects, a workspace of its own so that its crates stay out of the
engine's lockfile and cache keys; `docs/live.md` says how it works.

## Checks

`nix develop -c ./check` runs what CI runs. `./check build` stops before Playwright (`rust`, `fuzz` and `web` are its parts),
`./check e2e [args]` runs only Playwright against `web/dist`, rebuilt first when a web source is newer;
`./check shots [args]` does the same for the captures in `web/shots`, in light only, written to `$SHOTS` or `/tmp/satz-shots`.
`./check quick` builds the wasm for `pnpm -C web dev` and `./check e2e` in seconds: incremental, in many codegen units and without `wasm-opt`,
so its size and speed are not those of a release.
Before a commit: `./check build` and the affected specs; CI runs the full `./check` on the PR.
`./check web` also checks formatting (`vp fmt` in `web` writes it), copies (jscpd) and unused exports (knip).
The dev shell runs rustc through sccache, shared by all worktrees; it fails on `CARGO_INCREMENTAL=1`.
CI enters the smaller shells `.#rust`, `.#web`, `.#e2e` and `.#rules`, one per job; a tool a job needs goes into its shell.
Its wrapper moves a build script's `OUT_DIR` to `~/.cache/satz/out/<hash>`, so the paths in the
cache keys match across worktrees. `./check web` takes the wasm from `~/.cache/satz` while the
files hashed by its key in `check` are unchanged; a file the engine includes from elsewhere
belongs in that key.
Advisories and yanked crates are checked weekly and when a lockfile changes, in a workflow of its own, so a new advisory blocks no other PR.
The specs named in the `firefox` project of `web/playwright.config.ts` run in Firefox too.
CI runs e2e in 12 shards (`SHARD=i/12`) that split the spec files of each browser by their seconds in `web/e2e/seconds.json`;
`tools/e2e-seconds [run]` measures them again from a CI run, worth it when a spec file is added or grows.
`./check fuzz` (`cargo test --profile fuzz --lib fuzz`) sends random commands without debug assertions, as the released engine runs;
`SEEDS=600` runs more seeds, `SEED=7 VERBOSE=1` prints the commands of one.
`./check rules [seconds]` lets Bombadil use `web/dist` at random for a minute while the rules in `web/rules` hold; `./check rules replay TRACE` tries a run again.
A new rule is only added once a fault put in the app breaks it.
`./check every` tries every command with every kind of value on 3 documents and every pair of commands, and `./check rules every` every action in every
state of the interface; both end when nothing is left, after hours of one core. `PART=1/12` takes a share, `DOC=poster` one document, `ONLY="set.wrap move"` some commands;
`./check rules every` goes on where it was stopped (`MINUTES=300` stops it) when `TRACES` names the same folder, `./check rules every replay FILE` tries a fault's trace again. What needs 3 or more particular steps in a row is left to the random runs.
All of it runs nightly on the last green build of `main` and files what it finds.
`SATZ_WRITE_FIXTURES=1 cargo test fixture` writes the generated files in `web/src`
(`types.ts`, `testdata`, `unicode-names.txt`); `cargo test` fails when one is stale.

## Rules

- Rules a linter can check are `satz/…` rules in `web/lint/`, each with cases in `rules.test.ts`. An exception
  is a file in the rule's `excludeFiles` in `web/vite.config.ts`, never a disable comment.
- No comments.
- A keyboard shortcut is an `Action` in `web/src/commands.ts`; `onKey` in `web/src/keys.ts` is the only
  keydown dispatcher.
- A user command is an `Action`, so it reaches the command palette and shortcuts; check whether it
  also belongs in `MENU`, the toolbar or a panel.
- Values both sides need live in Rust and reach TS through `types.ts`.
- An arm of `Doc::apply` checks everything before it writes to Loro.
- `wasm-bindgen` in `engine/Cargo.toml` matches the flake's `wasm-bindgen-cli`,
  `@playwright/test` the nixpkgs `playwright-driver`, skrifa krilla's.
- UI changes follow `docs/design.md`. A UI decision I state goes into it with the change; no later
  change reverses it without asking me. A new feature gets a shot in `web/shots`.
