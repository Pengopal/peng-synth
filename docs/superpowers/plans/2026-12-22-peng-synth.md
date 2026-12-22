# PengSynth Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A static website that turns a CSV of real people into a differentially private synthetic CSV, entirely in the browser, with a landing page that lets visitors carry out a re-identification attack.

**Architecture:** The engine is a Rust library with no browser code. A thin Rust crate exposes it to the browser as WebAssembly, which runs in a Web Worker. Astro serves a static landing page, a Method page, and the tool as one React island at `/app`. A Content Security Policy blocks all outgoing connections, so the WebAssembly is built into the worker's script and never fetched.

**Tech Stack:** Rust 1.100 (edition 2024), wasm-bindgen 0.2, wasm-pack 0.15, serde with tsify, csv, statrs, proptest. Node 24, TypeScript (strict), Astro 7, React 19, Vitest 5, Playwright with axe. Cloudflare Workers static assets.

**Spec:** `docs/superpowers/specs/2026-12-22-peng-synth-design.md`

## Global Constraints

- δ = 1e-6 total: δ_c = 5e-7 (conversion), δ_k = 5e-7 (category release). Presets: Strict ε=1, Balanced ε=3 (default), Detailed ε=8.
- Budget shares of ρ: ranges 0.05, single columns 0.20, pair choice 0.10, pairs 0.65. With no range to find, pairs get 0.70.
- Limits: 100 MB, 500,000 rows, 50 columns. Warn under 1,000 rows.
- Nothing derived from real rows leaves the engine except through a function in `mechanisms.rs`. There are no exceptions: no shipped code compares synthetic rows with real ones.
- All privacy logic is Rust. TypeScript only draws the interface.
- `peng-synth-engine` depends on no browser crate, contains no `unsafe` (`#![forbid(unsafe_code)]`), and denies `clippy::unwrap_used`, `expect_used`, `panic` and `indexing_slicing` outside tests and `gum.rs`, `marginals.rs` (which index checked codes in hot loops). Bad input returns an error, never a panic.
- Seeded randomness exists only in tests, `peng-synth-eval`, and the fictional sample.
- No network requests after load, no storage APIs, no analytics, no third-party scripts, fonts or images.
- Everything is written from scratch, from the papers.
- Interface copy is plain language. "ε" appears only beside a plain explanation.
- Colours, type and spacing come from `web/src/styles/tokens.css` (from `pengopal-web`). Components use `var(--…)` only.
- Work on `feat/…` branches. Installing Rust, creating the GitHub repository, pushing and deploying each need the owner's go-ahead.

## Review Focus

1. **A file with a header but no rows, or one column:** a clear message, never NaN or a hang (Tasks 4 and 9).
2. **Excel-style CSVs (byte-order mark, semicolons, quoted line breaks, duplicate or blank headers, not UTF-8):** parsed correctly with unique headers, or a message saying to save as "CSV UTF-8" (Task 4).
3. **Noise wipes out a whole column, common with small files at Strict:** valid output, all "Other" or evenly spread (Tasks 7 and 9).
4. **The user cancels, picks another file mid-run, or the engine runs out of memory:** the old worker stops, its result never appears, and the page still works (Task 11).
5. **Numbers with thousands separators, currency signs or mixed text:** treated as categories unless every non-empty value parses. Never silently dropped (Task 4).

## Files

| Path | Responsibility |
|---|---|
| `Cargo.toml`, `rust-toolchain.toml` | Workspace; pins Rust 1.100.1 and the `wasm32-unknown-unknown` target |
| `crates/engine/src/types.rs`, `error.rs` | Shared types; `EngineError` |
| `crates/engine/src/accountant.rs` | ε, δ and ρ arithmetic, budget split, running total |
| `crates/engine/src/random.rs`, `mechanisms.rs` | Random source trait; every function that adds privacy noise |
| `crates/engine/src/table.rs`, `infer.rs` | Read and write CSV; guess column types |
| `crates/engine/src/domain.rs` | Private ranges and categories; encode rows as integers |
| `crates/engine/src/marginals.rs`, `select.rs` | Count tables; choose pairs |
| `crates/engine/src/consistency.rs`, `gum.rs` | Clean up noisy tables; build rows to match them |
| `crates/engine/src/decode.rs`, `fakes.rs`, `sample.rs` | Integers back to values; invented identifiers; fictional sample |
| `crates/engine/src/synthesize.rs` | Runs the whole pipeline |
| `crates/engine/src/quality.rs`, `datasheet.rs` | Quality card and data sheet, from private results only |
| `crates/wasm/src/lib.rs` | Browser bindings (`Session`) and the browser's random source |
| `crates/eval/` | Development only: benchmark on public data, and the hero's data. Never shipped |
| `web/src/worker/` | Worker entry and typed client |
| `web/src/pages/`, `web/src/components/{landing,tool}/` | Site |
| `docs/rust-notes.md` | Why each part of the Rust is written the way it is |

---

### Task 1: Rust in the browser with no network requests

**Files:** Create `Cargo.toml`, `rust-toolchain.toml`, `crates/{engine,wasm}/…`, `scripts/build-wasm.mjs`, `web/{package.json,astro.config.mjs,tsconfig.json,wrangler.jsonc,playwright.config.ts}`, `web/public/_headers`, `web/src/styles/tokens.css`, `web/src/layouts/Base.astro`, `web/src/pages/{index,app}.astro`, `web/src/worker/engine.worker.ts`, `.github/workflows/ci.yml`, `LICENSE` (MIT); Test `web/tests/e2e/network.spec.ts`

**Produces:** npm scripts in `web`: `wasm`, `dev`, `build` (runs `wasm` first), `check`, `test`, `test:e2e`. Generated `web/src/worker/generated/{peng_synth.js,peng_synth.d.ts,wasm-bytes.ts}`, git-ignored, where `wasm-bytes.ts` exports `wasmBytes(): Uint8Array`. `Base.astro` with props `title: string`, `description: string`.

- [ ] **Step 1:** With the owner's yes, install Rust through rustup. The Visual Studio linker it needs is already on this PC.
- [ ] **Step 2:** Scaffold. The wasm crate exports `version() -> String`. `/app` starts the worker and shows the version. Take tokens and fonts from `pengopal-web`, and the wrangler and CI shape from `peng-lift`. Wrangler name `peng-synth`, route `synth.pengopal.com`.
- [ ] **Step 3: Write the failing tests.** On `/` and `/app`, `await page.evaluate(() => fetch('/robots.txt').then(() => 'sent', () => 'blocked'))` equals `'blocked'`. On `/app`, the engine version appears, and no `.wasm` file is requested.
- [ ] **Step 4:** Run `npm run build && npm run test:e2e`. Expected: FAIL, received `'sent'`.
- [ ] **Step 5:** `build-wasm.mjs` runs `wasm-pack build crates/wasm --target web --release`, then writes the `.wasm` file as base64 into `wasm-bytes.ts`. The worker calls `initSync({ module: wasmBytes() })`.
- [ ] **Step 6:** Set the page policy in Astro's `security.csp`: `default-src 'none'; connect-src 'none'; script-src 'self'; worker-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'`. In `_headers`, send the same policy plus `frame-ancestors 'none'` but without `default-src`, `script-src` and `style-src`. Workers obey the header, not the page's policy: this blocks their requests while letting WebAssembly start. A trial in Chrome confirmed that this combination works, that fetching the `.wasm` is blocked, and that adding a plain `script-src 'self'` to the header stops WebAssembly.
- [ ] **Step 7:** Run again. Expected: PASS. CI runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, then the web checks. Commit `feat: Rust engine in the browser with connections blocked`.

### Task 2: Privacy arithmetic

**Files:** Create `crates/engine/src/{types,error,accountant}.rs`; tests inside `accountant.rs`

**Produces:**
```rust
pub const DELTA: f64 = 1e-6; pub const DELTA_C: f64 = 5e-7; pub const DELTA_K: f64 = 5e-7;
pub struct Epsilon(f64);                                    // Epsilon::new(f64) -> Result<Epsilon, EngineError>
pub struct Budget { pub range: f64, pub one_way: f64, pub select: f64, pub pairs: f64 }   // shares of ρ
pub fn rho_for(e: Epsilon) -> f64
pub fn epsilon_for(rho: f64) -> f64                         // ρ + 2√(ρ·ln(1/DELTA_C))
pub fn split_budget(e: Epsilon, needs_ranges: bool) -> Budget
pub fn worst_case_guess(rho: f64) -> f64                    // (1 + √(ρ/2) + DELTA) / 2, at most 1
pub struct Total { pub epsilon: f64, pub delta: f64 }
pub fn total_after(runs: &[Epsilon]) -> Total               // delta = n·DELTA_K + DELTA_C
```

- [ ] **Step 1: Write the failing tests:** `rho_for` of 1, 3, 8 is 0.016662, 0.140859, 0.874797 (±1e-6); `epsilon_for(rho_for(3))` is 3 (±1e-9); `worst_case_guess(rho_for(3))` is 0.6327 (±1e-4); `total_after(&[3, 3])` is ε 4.32515 (±1e-5), δ 1.5e-6; `Epsilon::new` rejects 0, −1, NaN and infinity; the four shares sum to ρ within 1e-12 (proptest).
- [ ] **Step 2:** Run `cargo test -p peng-synth-engine accountant`. Expected: FAIL. Implement. Expected: PASS. Commit `feat: privacy accounting`.

### Task 3: Exact noise

**Files:** Create `crates/engine/src/{random,mechanisms}.rs`; Test `crates/engine/tests/mechanisms.rs`

**Produces:**
```rust
pub trait RandomSource { fn next_u64(&mut self) -> u64; /* provided: */ fn below(&mut self, n: u128) -> u128; fn unit(&mut self) -> f64; }
pub fn discrete_gaussian(var: Ratio, rng: &mut impl RandomSource) -> Result<i64, EngineError>   // Ratio { num: u128, den: u128 }
pub struct Noisy { pub values: Vec<f64>, pub sigma: f64 }
pub fn noisy_counts(counts: &[u32], rho: f64, k: u32, rng: &mut impl RandomSource) -> Result<Noisy, EngineError>
pub fn noisy_scores(scores: &[f64], rho: f64, k: u32, rng: &mut impl RandomSource) -> Result<Vec<f64>, EngineError>
pub fn released_keys(noisy: &Noisy, k: u32, delta_column: f64) -> Vec<usize>
```

`noisy_counts`: σ² = k²/(2ρ), rounded **up** to a fraction with denominator 1024.
`noisy_scores` (pair choice): for m scores, round each to a grid of 1/64, which makes the per-score sensitivity Δ = 4k + 1/64; σ² = mΔ²/(2ρ).
`released_keys`: keep a key when noisy count > k + 1 + σ·z(1 − delta_column/k), where z is the inverse normal CDF from `statrs`. The extra 1 covers the gap between the discrete and continuous tails.
All integer arithmetic is checked `u128`; overflow returns `EngineError::Arithmetic`.

- [ ] **Step 1: Write the failing tests**, seeded with ChaCha20, 200,000 draws: for σ = 5 and 67, the mean is within 4 standard errors of 0 and the standard deviation within 1% of σ; for σ² = 1, the frequencies of −3…3 pass a chi-squared test at p > 0.001 against exp(−x²/2). With k = 1, σ = 16.32, delta_column = DELTA_K/15: count 88 is dropped and count 91 kept. 1,225 pairs at ε = 0.1 and k = 5 don't overflow.
- [ ] **Step 2:** Add a test that `cargo tree -p peng-synth-engine -e normal` lists no `rand`, `rand_chacha` or `wasm-bindgen`.
- [ ] **Step 3:** Run, expect FAIL. Implement the Canonne–Kamath–Steinke sampler (algorithms 1–3 of arXiv 2004.00010) with no floating point in the accept/reject steps. Expected: PASS. Commit `feat: exact discrete Gaussian noise`.

### Task 4: Read CSVs and guess column types

**Files:** Create `crates/engine/src/{table,infer}.rs`; tests inside each

**Produces:**
```rust
pub(crate) struct Table { pub names: Vec<String>, pub columns: Vec<Vec<String>>, pub rows: usize }   // "" means missing
pub struct RealTable(Table);                                 // private field. Public methods: rows(), preview(n) for the column-check step
pub struct SyntheticTable(Table);                            // private field. Only `synthesize` makes one. Public methods: preview(n), charts()
pub enum Role { Category, Number, Date, Identifier, Drop }
pub enum FakeKind { Sequence, Name, Email, Phone, Uuid }
pub enum DateFormat { Ymd, Mdy, Dmy }
pub struct ColumnSpec { pub name: String, pub role: Role, pub decimals: u8, pub range: Option<(f64, f64)>, pub public_values: Option<Vec<String>>, pub fake: Option<FakeKind>, pub date_format: Option<DateFormat> }
pub struct Person { pub column: String, pub max_rows: u32 }
pub struct Plan { pub columns: Vec<ColumnSpec>, pub person: Option<Person> }
pub enum EngineError { Empty, NoRows, TooBig, TooManyRows, TooManyColumns, NotUtf8, Malformed { line: u64 }, BadPlan(String), Arithmetic }
pub fn read_csv(bytes: &[u8]) -> Result<RealTable, EngineError>
pub fn write_csv(t: &SyntheticTable) -> Vec<u8>              // real rows cannot be exported: it won't compile
pub fn infer_plan(t: &RealTable) -> Plan
```

- [ ] **Step 1: Write the failing CSV tests:** byte-order mark removed; `;` and tab delimiters detected; a quoted line break stays in one cell; headers `a,a,` become `a`, `a_2`, `column_3`; header-only input gives `NoRows`; an empty file gives `Empty`; 51 columns gives `TooManyColumns`; Windows-1252 bytes give `NotUtf8`; writing any table and reading it back gives the same table (proptest, on the inner `Table`); a `compile_fail` doc test shows `write_csv` rejects a `RealTable`; arbitrary bytes never panic (proptest).
- [ ] **Step 2: Write the failing inference tests:** `1,234` and `$5` mixed with `n/a` gives `Category`; all-numeric with 2 distinct values gives `Category`; ISO dates give `Date`; `03/04/2020` alone gives `Date` with `Mdy`, and a later `13/04/2020` switches it to `Dmy`; email, phone and UUID patterns give `Identifier`; a header whose last word is id, name, email, phone, ssn or address, or text more than 90% unique, gives `Identifier`.
- [ ] **Step 3:** Run, expect FAIL. Implement with the `csv` crate. Expected: PASS. Commit `feat: CSV reading and column types`.

### Task 5: Private ranges, categories and rows per person

**Files:** Create `crates/engine/src/domain.rs`; tests inside

**Produces:**
```rust
pub enum Cell { Value(String), Other, Missing, Zero, Range { lo: f64, hi: f64, fine: Vec<f64> } }
pub struct Domain { pub spec: ColumnSpec, pub cells: Vec<Cell>, pub one_way: Vec<f64>, pub rho: f64 }
pub(crate) struct Encoded { pub domains: Vec<Domain>, pub codes: Vec<Vec<u16>>, pub rows: usize }   // real data: never public
pub(crate) fn cap_rows(t: &RealTable, person: Option<&Person>, rng: &mut impl RandomSource) -> RealTable
pub(crate) fn build_domains(t: &RealTable, plan: &Plan, b: &Budget, k: u32, rng: &mut impl RandomSource) -> Result<Encoded, EngineError>
```

`Encoded` is private to the crate. Together with `RealTable`, this means the browser bindings can show the user the first rows of their own file and nothing else from it.

- Dates become whole days before anything else. Identifiers and dropped columns never enter this module.
- **Ranges:** when `spec.range` is missing, count values in fixed public buckets [2^i, 2^(i+1)) for i = −20…40, mirrored for negatives, plus zero. Add noise with that column's equal share of `b.range`. The range spans the outermost buckets above 4σ; if none, use [0, 1]. Values outside are clamped.
- **Numbers:** one-way counts over 256 equal cells plus `Zero` and `Missing`. Then, from the noisy counts only, merge neighbours into at most 32 `Range` cells of similar size, keeping the fine shape for decoding.
- **Categories:** noisy counts, then `released_keys` with `DELTA_K / number of thresholded columns`; keep the 100 largest; everything else maps to `Other`. `public_values` skip the threshold, and unlisted values map to `Other`.

- [ ] **Step 1: Write the failing tests:** a value held by one person never appears in `cells` over 500 seeded runs at ε = 8; adding one row with 10^9 to an age column leaves the range at or below 256 in at least 99 of 100 runs at ε = 3; public values absent from the data are still present in `cells`; `cap_rows` keeps at most `max_rows` per person, chosen at random; a wholly missing column gives a valid domain; every code is less than `cells.len()` (proptest).
- [ ] **Step 2:** Run, expect FAIL. Implement. Expected: PASS. Commit `feat: private column domains`.

### Task 6: Count pairs and choose which to keep

**Files:** Create `crates/engine/src/{marginals,select}.rs`; tests inside each

**Produces:**
```rust
pub struct Pair { pub a: usize, pub b: usize }
pub struct NoisyPair { pub pair: Pair, pub counts: Vec<f64>, pub rho: f64 }                  // row-major: a × b
pub(crate) fn count_pair(e: &Encoded, p: Pair) -> Vec<u32>
pub(crate) fn dependence(e: &Encoded, p: Pair) -> f64                                        // Σ|n_ab − n_a·n_b/n|; 0 when n = 0
pub(crate) fn choose_pairs(noisy_dependence: &[f64], pairs: &[Pair], cells: &[usize], rho: f64, k: u32) -> Vec<Pair>
pub(crate) fn measure_pairs(e: &Encoded, chosen: &[Pair], rho: f64, k: u32, rng: &mut impl RandomSource) -> Result<Vec<NoisyPair>, EngineError>
```

Give chosen pair i the share ρᵢ = ρ·cᵢ^(2/3) / Σc^(2/3), where c is its cell count. The expected noise error is then k·(Σc^(2/3))^(3/2) / √(πρ). Starting from no pairs, keep adding the pair that most reduces *noise error + dependence of the pairs left out*, and stop when none does. Keep ρ in the formula: without it the privacy level has no effect on which pairs are chosen.

- [ ] **Step 1: Write the failing tests:** adding or removing any one row changes `dependence` by less than 4 (proptest, 10,000 random tables); two identical columns among eight random ones are chosen at ε = 3 with 20,000 rows; a larger ρ never selects fewer pairs for the same scores; the shares from `measure_pairs` sum to `rho`.
- [ ] **Step 2:** Run, expect FAIL. Implement. Expected: PASS. Commit `feat: private pair selection`.

### Task 7: Make the noisy tables agree

**Files:** Create `crates/engine/src/consistency.rs`; tests inside

**Produces:**
```rust
pub struct PairTable { pub pair: Pair, pub p: Vec<f64>, pub rho: f64 }
pub struct Model { pub domains: Vec<Domain>, pub total: f64, pub one_way: Vec<Vec<f64>>, pub pairs: Vec<PairTable> }   // probabilities
pub(crate) fn make_consistent(domains: Vec<Domain>, pairs: Vec<NoisyPair>) -> Model
```

`total` is the variance-weighted average of the noisy table sums, at least 1. Repeat 10 times: for each column, average its totals across every table that includes it, weighted by inverse variance, and spread the correction evenly over each table's cells; then clip negatives and subtract the excess evenly from positive cells until each table sums to `total` (norm-sub). Finish by dividing by `total`.

- [ ] **Step 1: Write the failing tests** (proptest): every table is non-negative and sums to 1 within 1e-9; a column's totals agree across tables within 0.01 for tables with σ < 1% of the total; tables whose noisy counts are all negative come out uniform, with no NaN.
- [ ] **Step 2:** Run, expect FAIL. Implement. Expected: PASS. Commit `feat: consistent noisy tables`.

### Task 8: Build rows and turn them back into values

**Files:** Create `crates/engine/src/{gum,decode,fakes}.rs`; tests inside each

**Produces:**
```rust
pub(crate) fn build_rows(m: &Model, rows: usize, rng: &mut impl RandomSource, on_progress: &mut dyn FnMut(f64)) -> Vec<Vec<u16>>
pub(crate) fn decode(codes: &[Vec<u16>], m: &Model, plan: &Plan, rng: &mut impl RandomSource) -> SyntheticTable   // input column order, Drop omitted
pub(crate) fn fake_column(kind: FakeKind, rows: usize, rng: &mut impl RandomSource) -> Vec<String>
```

`build_rows` is PrivSyn's Gradually Update Method (paper section 5). Start each column from its one-way table. For up to 100 rounds, visit pairs from worst error to best. Move rows from over-full cells to under-full ones: half by copying a whole matching row, half by changing only the two columns. The step size starts at 1 and is multiplied by 0.84 every 20 rounds. Stop early when mean error improves by less than 1e-4 over 5 rounds.

- [ ] **Step 1: Write the failing tests:** for a model with exact tables from 20,000 correlated rows, the average L1 error over pairs is below 0.05; `rows` of 1 and of 100,000 both return exactly that many; numbers respect `decimals` and the range; missing cells decode to `""`; fake emails end in `@example.com`, fake phones use 555-0100 to 555-0199; `fake_column` takes no real data (by its signature).
- [ ] **Step 2:** Run, expect FAIL. Implement. Expected: PASS. Commit `feat: row builder and decoding`.

### Task 9: The whole pipeline, and an attack on it

**Files:** Create `crates/engine/src/{synthesize,sample}.rs`; Test `crates/engine/tests/synthesize.rs` and, for the audit, `crates/engine/src/audit.rs` (`#[cfg(test)]`, so it can reach the noise-free control)

**Produces:**
```rust
pub enum Stage { ReadingColumns, AddingNoise, ChoosingLinks, BuildingRows }
pub struct Certificate { pub epsilon: f64, pub delta: f64, pub rho: f64, pub worst_case_guess: f64, pub rows_per_person: u32, pub created_with: String }
pub struct Synthetic { pub table: SyntheticTable, pub certificate: Certificate, pub model: Model }        // model holds noisy values only
pub enum Rows { Auto, Exactly(u32) }                                                             // 1 to 500,000
pub fn synthesize(t: &RealTable, plan: &Plan, e: Epsilon, rows: Rows, rng: &mut impl RandomSource, on_progress: &mut dyn FnMut(Stage, f64)) -> Result<Synthetic, EngineError>
pub fn clinic_csv(rows: usize) -> Vec<u8>                                                        // fixed seed; fictional; default use 20,000
```

`Synthetic` never carries the real row count. With `Rows::Auto`, output size is the noisy total, rounded and limited to 1–500,000. `clinic_csv` has 8 columns (patient name, area, birth year, sex, visit date, department, diagnosis, cost), and exactly one row matches Nadia's three facts. It uses its own small fixed generator, so the engine needs no `rand` crate.

- [ ] **Step 1: Write the failing pipeline tests:** 1,000 input rows with `Exactly(5000)` give exactly 5,000; column names and order are preserved; a one-column file, a one-row file and an all-missing column all give valid output at ε = 1; two runs with different seeds differ; a unique string planted in a category column is absent from the CSV over 200 runs at ε = 8.
- [ ] **Step 2: Write the failing audit.** Take a 200-row table and the same table plus one extreme row, whose category value is marked public so the threshold can't hide it. Run each 2,000 times at ε = 1 and record one statistic, the output count of the extreme row's cell. Pick the best threshold attack on the first half of the runs, then measure it on the second half: its lower confidence bound on ε (Clopper–Pearson, 99.9%) must be at most 1. Add a control: with a noise-free test build of the pipeline (`#[cfg(test)]` only), the same audit must exceed 1, proving it can catch a broken version. Spread the runs over CPU threads and keep the audit under 60 seconds in a release build.
- [ ] **Step 3:** Run, expect FAIL. Implement. Expected: PASS. Commit `feat: end-to-end synthesis with privacy audit`.

### Task 10: Quality card, data sheet and benchmark

**Files:** Create `crates/engine/src/{quality,datasheet}.rs`, `crates/eval/src/{main,metrics,forest,benchmark}.rs`; tests inside each

**Produces:**
```rust
pub enum Rating { Close, Fair, Rough }                       // expected error < 0.05, < 0.15, otherwise
pub enum Advice { MoreRows, FewerColumns, MarkPublic, LessStrict }
pub struct ColumnQuality { pub name: String, pub expected_error: f64, pub rating: Rating }
pub struct LinkQuality { pub a: String, pub b: String, pub expected_error: f64, pub rating: Rating }
pub struct Quality { pub columns: Vec<ColumnQuality>, pub links: Vec<LinkQuality>, pub merged: Vec<String>, pub advice: Vec<Advice> }
pub fn quality_of(m: &Model, k: u32) -> Quality
pub fn data_sheet(c: &Certificate, q: &Quality, plan: &Plan, file_name: &str) -> String        // standalone HTML, no scripts
// crates/eval, never shipped
struct Csv { names: Vec<String>, columns: Vec<Vec<String>> }                                   // eval parses CSV bytes itself
fn column_similarity(real: &Csv, synthetic: &Csv) -> Vec<(String, f64)>                        // 1 − total variation
fn usefulness(real: &Csv, synthetic: &Csv, target: &str) -> (f64, f64)                     // macro F1 trained on real, on synthetic
```

`expected_error` for a table is min(1, ½·√(2/π)·Σσᵢ / total), where σᵢ = k·√(mergedᵢ/(2ρ)) and mergedᵢ is how many fine cells were joined into cell i (1 for categories and pairs). `merged` lists columns whose noisy `Other` share is above 1%. `advice` is empty unless a column is Rough. `quality_of` takes the private model and nothing else, so its signature shows it can't see real rows.

- [ ] **Step 1: Write the failing tests:** 10 cells, ρ = 0.01, k = 1, total 10,000 gives `expected_error` 0.00282 and `Close`; the same table with total 100 gives 0.2821 and `Rough` with non-empty `advice`; error falls as ε rises; the data sheet contains ε, δ and every kept column name, escapes `<script>` in a column name, and contains no `<script>` tag.
- [ ] **Step 2:** Run, expect FAIL. Implement. Expected: PASS. Commit `feat: quality card and data sheet`.
- [ ] **Step 3:** Write the eval metrics, tested on real against itself (similarity 1) and real against shuffled columns (similarity 1, lower usefulness). The forest is 50 trees of depth 8 on at most 10,000 rows. Both usefulness models are tested on the same held-out 20% of real rows.
- [ ] **Step 4:** Write `cargo run --release -p peng-synth-eval -- benchmark --data <folder>` for the public UCI Adult dataset, at ε = 1, 3, 8 with 5 seeds each, one thread per ε. Datasets are not committed. **Release gate:** average F1 doesn't fall by more than 0.01 as ε rises; F1 beats the version with no pairs at every ε; `expected_error` averaged over columns is within a factor of 2 of the true error. Save results to `docs/benchmark.md`. If the gate fails, stop and fix the engine before building any interface.

### Task 11: Browser bindings and the tool

**Files:** Modify `crates/wasm/src/lib.rs`, `web/src/worker/engine.worker.ts`, `web/src/pages/app.astro`; Create `web/src/worker/client.ts`, `web/src/components/tool/{Tool,AddData,Columns,PrivacyLevel,Results,QualityCard}.tsx`, `web/src/components/tool/state.ts`; Test `crates/wasm/tests/web.rs`, `web/tests/tool/state.test.ts`, `web/tests/e2e/tool.spec.ts`

**Consumes:** `read_csv`, `infer_plan`, `synthesize`, `quality_of`, `data_sheet`, `clinic_csv`, `total_after`, `write_csv`.

**Produces:** the TypeScript types are generated from the Rust ones by `tsify`, so the two can't drift apart.
```rust
#[wasm_bindgen] impl Session {                               // one open file
  pub fn open(bytes: &[u8], file_name: String) -> Result<Session, JsError>;
  pub fn sample() -> Session;
  pub fn overview(&self) -> Overview;                        // { preview: first 20 rows, plan, rows }
  pub fn run(&mut self, plan: Plan, epsilon: f64, rows: Option<u32>, on_progress: &js_sys::Function) -> Result<RunOutput, JsError>;
}                                                            // RunOutput { csv: Vec<u8>, data_sheet, preview, charts, certificate, quality, total }
```
```ts
function startEngine(): { load(f: File | 'sample'): Promise<Overview>; run(p: Plan, epsilon: number, rows: number | null, onProgress: (s: Stage, f: number) => void): Promise<RunOutput>; stop(): void }
```

The browser's random source is `getrandom` with its `wasm_js` feature, which calls `crypto.getRandomValues`. Only this crate enables it. If randomness fails, the run fails.

- [ ] **Step 1:** Run `ui-consistency:finding-patterns` against `peng-opa/apps/web` and `pengopal-web`, and save the checklist to `docs/ui-checklist.md`. Load the `dataviz` skill before any chart.
- [ ] **Step 2: Write the failing browser tests:**
  - Sample → Balanced → Results works with `context.setOffline(true)` set after load, with zero requests.
  - The downloaded file is named `clinic_visits-synthetic.csv` and has the 8 expected headers. The data sheet states ε, δ, the method and the column types, and never the real row count.
  - "Your file is in this tab only" stays visible on every step.
  - From the sample, a user reaches a finished download in four clicks, touching no settings.
  - Asking for 100,000 rows gives a file with exactly 100,000.
  - After a run, the results page contains neither the real row count nor a planted one-of-a-kind value from the input.
  - Two Balanced runs show a total of ε 4.33.
  - Choosing a new file mid-run shows only the new file's columns.
  - If the worker crashes, the page says so in plain words and a new file still works.
  - A 500-row file shows the small-file warning before the Generate button.
  - Malformed and non-UTF-8 files each show a message naming the problem and keep the drop area usable.
  - `localStorage`, `sessionStorage` and IndexedDB stay empty.
  - axe finds no violations on each step, in light and dark, at 375 and 1280 px.
- [ ] **Step 3:** Run, expect FAIL. Implement the four steps from the spec. State is a reducer; `stop()` terminates the worker. Expected: PASS.
- [ ] **Step 4:** Check the release gates in the browser: a file the size of Adult (30,000 rows, 15 columns) finishes in under 15 seconds, and the worker's script is under 1 MB compressed.
- [ ] **Step 5:** Run `ui-consistency:verifying`, fix what it finds, commit `feat: the synthetic data tool`.

### Task 12: Landing page

**Files:** Create `crates/eval/src/hero.rs`, `web/src/content/{hero-data.json,landing.ts}`, `web/src/components/landing/{Hero,FindNadia,Cases,NotEnough,NoiseDemo,CheckIt,Limits}.astro`, `web/src/scripts/{find-nadia,noise-demo}.ts`; Modify `web/src/pages/index.astro`; Test `crates/eval/tests/hero.rs`, `web/tests/e2e/landing.spec.ts`

- [ ] **Step 1:** Load `frontend-design:frontend-design`. Build a static version of the hero first and show the owner screenshots (light, dark, phone) before the other sections.
- [ ] **Step 2: Write the failing tests:**
  - The three facts applied to the real sample leave exactly 1 row, and each step's count on the page equals the count in the data.
  - `hero-data.json` matches a fresh run of `peng-synth-eval hero` with its fixed seed. Its synthetic side is genuine engine output at ε = 3, not written by hand.
  - All three facts work by keyboard, and the remaining count is announced through a live region.
  - With reduced motion, the end state shows with no animation.
  - With JavaScript off, the headline, the finished attack and every section are readable.
  - Every claim in the "It has happened before" and "Why synthetic isn't enough" sections has a link to its source.
  - The engine isn't loaded until the noise demo is near the screen.
- [ ] **Step 3:** Run, expect FAIL. Build the seven sections in the spec's order with its wording for facts and figures. Rows fall away with `transform` and `opacity` only; draw at most 200 rows and state the full count in text. The noise demo calls the real `noisy_counts` through the worker, on fictional counts. Expected: PASS.
- [ ] **Step 4:** Lighthouse on the built site: performance and accessibility at least 95 on mobile. Commit `feat: landing page`.

### Task 13: Method page, README and release check

**Files:** Create `web/src/pages/{method,404}.astro`, `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `web/public/robots.txt`; Test `web/tests/e2e/site.spec.ts`

- [ ] **Step 1:** Write the Method page: the guarantee, the budget split, the assumptions and the limits, all from the spec, plus the benchmark table from `docs/benchmark.md`.
- [ ] **Step 2:** Write the README in the shape of PengLift's, with a section on the Rust engine: why Rust, how the crates divide, how real rows are kept out of reach by the type system, and how the privacy audit works. It cites PrivSyn (Zhang et al., 2021) and the discrete Gaussian paper.
- [ ] **Step 3:** Test that every internal link resolves, every page has a unique title and description, and the numbers on the Method page equal the constants in `accountant.rs`.
- [ ] **Step 4:** Run everything: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --release`, and in `web`: `npm run check`, `npm test`, `npm run build`, `npm run test:e2e`. Expected: all pass. Commit `docs: method, README and contributing guide`.
- [ ] **Step 5:** Ask the owner before creating `Pengopal/peng-synth` on GitHub, pushing, or deploying.

## Making the Rust yours

The owner wants to present this as Rust experience, so the project has to leave them able to explain and change it.

- After each of Tasks 2–10, add a short section to `docs/rust-notes.md`: what the code does, which Rust ideas it uses (ownership, traits, error types, module privacy) and one question an interviewer might ask about it, with the answer.
- **Suggested for the owner to write, against the tests already in place:** the accountant (Task 2), the invented identifiers (`fakes.rs`, Task 8) and the quality card (Task 10). Each is small and self-contained. The builder reviews them. If the owner would rather not, the builder writes them.

## Order and checkpoints

Tasks 1–10 run in order; 11 and 12 both need 9, and 13 is last. The owner looks at three points: the benchmark results (after Task 10), the hero (Task 12, step 1), and the finished site before anything is published.
