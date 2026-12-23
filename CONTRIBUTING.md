# Contributing to peng-synth

Thanks for helping. This page covers how the repository is laid out, how to run it, and the rules every change follows.

## Getting set up

You need Rust, Node.js 24 or newer, and Chrome for the browser tests. In `web`, run `npm ci`, then `npm run dev`.

## Repository layout

| Path | What lives there |
|---|---|
| `crates/engine/src/accountant.rs` | The privacy budget: what a level allows and how it's shared |
| `crates/engine/src/mechanisms.rs`, `random.rs` | Every function that adds noise, and where randomness comes from |
| `crates/engine/src/table.rs`, `infer.rs` | Reading and writing CSVs, and guessing column types |
| `crates/engine/src/domain.rs`, `marginals.rs`, `select.rs` | Private categories and ranges, counting, and choosing pairs |
| `crates/engine/src/consistency.rs`, `gum.rs`, `decode.rs`, `fakes.rs` | From noisy counts to finished rows |
| `crates/engine/src/quality.rs`, `datasheet.rs`, `charts.rs` | What the results page shows |
| `crates/engine/src/audit.rs` | The attack on the engine |
| `crates/wasm` | Browser bindings |
| `crates/eval` | The benchmark and the site's numbers. Never shipped |
| `web/src/components/tool`, `web/src/worker` | The tool, and the worker the engine runs in |
| `web/src/pages`, `web/src/components/landing`, `web/src/content` | The site and its words |

## Making a change

1. **Branch** from `main` (`feat/…`, `fix/…`, `docs/…`).
2. **Write the failing test first**, then the code. Bug fixes start with a test that reproduces the bug.
3. **Keep tests useful.** Test what people depend on, not implementation details.
4. **Run the checks** before pushing. From the root:

   ```bash
   cargo fmt --check
   ```

   ```bash
   cargo clippy --all-targets -- -D warnings
   ```

   ```bash
   cargo test --release
   ```

   And from `web`:

   ```bash
   npm run build
   ```

   ```bash
   npm run check
   ```

   ```bash
   npm test
   ```

   ```bash
   npm run test:e2e
   ```

5. **Open a pull request** against `main` with what changed, why, and how you tested it. CI must be green.

## Rules every change follows

- **Nothing worked out from real rows leaves the engine without noise.** It has to go through a function in
  `mechanisms.rs` and be paid for out of the budget. That includes counts, ranges, warnings and error messages.
- **No comparing the result with the real data** in anything that ships. Only `crates/eval` may, on public data.
- **Explain the privacy cost.** A change to what the engine measures says in the pull request how far one person can move
  it, and has a test.
- **All privacy code is Rust**, and the engine stays free of browser code, `unsafe` code and random-number crates.
- **No network, storage, analytics or third-party files in the tool.** The tests fail if it makes a request. Only the home
  and Method pages count visits, with Cloudflare Web Analytics.
- **Numbers on the site come from the engine.** After changing it, run the commands at the top of
  `crates/eval/src/main.rs`. The tests fail if the site is out of date.
- **Plain language.** Say "How private?", not "epsilon". Never call the method the best or the most accurate.
- **Only public or made-up data** in tests, issues and pull requests.

## Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org): `feat(engine): …`, `fix(tool): …`, `docs: …`, `test: …`,
`chore: …`. Keep the subject under 72 characters and explain the why in the body.

## Reporting problems

- **Bugs:** open an issue with steps to reproduce, what you expected, and what happened.
- **Security or privacy problems:** don't open a public issue; see [SECURITY.md](SECURITY.md).
