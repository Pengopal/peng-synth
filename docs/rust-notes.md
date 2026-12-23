# Notes on the Rust

One section per part of the engine: what it does, the Rust ideas in it, and a question you might be asked about it.

## Privacy arithmetic (`accountant.rs`)

Turns a privacy level (ε) into a noise budget (ρ), shares it between the steps, and adds up repeated runs.

- **Newtype:** `Epsilon` wraps an `f64` in a private field. The only way to make one is `Epsilon::new`, which checks it,
  so no other function has to ask whether ε is negative or NaN.
- **Error type:** one `EngineError` enum for the whole engine, returned through `Result`, instead of panicking.

**Why not just pass an `f64`?** Then every function that takes it must check it or trust its caller. With the newtype, an
invalid value can't exist. This is often called "parse, don't validate".

## Exact noise (`random.rs`, `mechanisms.rs`)

Adds whole-number Gaussian noise that has exactly the right probabilities. Ordinary floating-point noise has gaps that
attackers have used.

- **Traits:** `RandomSource` needs one method, `next_u64`, and provides the rest. The browser supplies its cryptographic
  generator and the tests supply a repeatable one. Neither the engine nor the algorithm knows which it has.
- **Generics:** `&mut impl RandomSource` is compiled separately for each source, so there is no cost at run time.
- **Checked arithmetic:** fractions use `u128` with `checked_mul`. An overflow becomes an error, never a wrong number.

**What is the difference between `impl Trait` and `dyn Trait`?** `impl` picks the code at compile time: faster, but one
copy per type. `dyn` looks it up at run time through a table of function pointers: one copy, slightly slower. The engine uses
`impl` for randomness, called millions of times, and `dyn` for progress reports, called about a hundred times.

## CSV and column types (`table.rs`, `infer.rs`)

Reads the file, then guesses whether each column is a category, number, date or identifier.

- **Types that prevent a mistake:** real rows are a `RealTable` and invented ones a `SyntheticTable`. `write_csv` only
  accepts the second. A `compile_fail` documentation test proves that exporting real rows doesn't compile.
- **Module privacy:** the table inside each is `pub(crate)`, so code outside the engine can't open one up or build one.
- **Borrowing:** column guessing works on `&str` slices of the loaded file and copies nothing.
- **A small state machine:** `open_quote` walks the file with a four-state enum and one `match`, to find a quote mark that
  never closes. The `csv` crate would read the rest of the file as one value and say nothing.

**Two types hold the same data. Isn't that duplication?** The wrapper disappears when compiled. What it buys is that "never
export real rows" is checked on every build, not just remembered.

## Private categories and ranges (`domain.rs`)

Decides, with noise, which categories are common enough to show and where a number column begins and ends.

- **Enums with data:** `Cell` is `Value(String)`, `Other`, `Missing`, `Zero` or `Range { lo, width, fine }`. A `match`
  that forgets one doesn't compile.
- **`let … else`:** `cap_rows` uses it to leave out rows with no ID.
- **Slices without copying:** `join_steps` returns `Vec<&[f64]>`, views into one list of counts.

**Why not treat rows with no ID as one person?** An independent review found this. Strangers would share one limit, so adding
one person could push other people's rows out, a bigger change than the noise is sized for. Now those rows are left out.

**Why does `join_steps` need no lifetime written out?** It has one reference going in, so the compiler assumes the
references coming out borrow from it (lifetime elision). With two going in, you would have to say which.

## Choosing pairs (`marginals.rs`, `select.rs`)

Scores how strongly each pair of columns is linked, adds noise to the scores, then keeps the pairs worth their share of the
budget.

- **Closures that capture:** `noise` in `worth_keeping` holds on to the budget, so the loop reads like the formula.
- **Iterators:** counting, scoring and filtering are chains that compile to the same loop you would write by hand.
- **Collecting into `Result`:** `measure_pairs` collects many `Result`s into one, and stops at the first error.

**Why `total_cmp` instead of `partial_cmp`?** `f64` has NaN, which isn't comparable, so `partial_cmp` returns an `Option`.
`total_cmp` orders every value, so there is nothing to unwrap.

## Making tables agree (`consistency.rs`)

Noise leaves negative counts and tables that disagree. This averages what they say and removes the negatives. It works
only on private numbers, so it costs no privacy.

- **Mutable borrows:** `agree_on_column` holds a `&mut` to several pair tables at once. `iter_mut` allows that because it
  can never hand out the same one twice.
- **Ownership as a boundary:** `make_consistent` takes the noisy tables by value. Nobody can go back to the unrepaired ones.

**Why can't you write `&mut pairs[0]` and `&mut pairs[1]` together?** The compiler can't tell that the two positions
differ. Use `iter_mut`, `split_at_mut` or `get_disjoint_mut`, which prove it.

## Building rows (`gum.rs`, `decode.rs`, `fakes.rs`)

Starts with random rows and adjusts them until they match the private tables. Then writes them out as values, with invented
names and IDs.

- **Reusing memory:** `Workspace` keeps its lists between tables, which avoids thousands of allocations.
- **A narrow exception:** the linter forbids `list[i]` because it can panic. This file switches that off, and says why: it
  creates every index itself, in the busiest loop of the program.
- **Safety by signature:** `fake_column` takes a kind, a count and randomness. It is never given real data, so it can't
  leak any.

**What did the benchmark catch here that the tests hadn't?** Columns with no links slowly drifted, because matching the
others copies whole rows. True error was 9% where 1.8% was expected. The fix has its own test.

## The pipeline and the attack (`synthesize.rs`, `audit.rs`)

Runs every step in order. The audit then attacks it 4,000 times, trying to tell whether one person was in the file.

- **Scoped threads:** `thread::scope` lets the threads borrow the table directly, with no `Arc`, because they must finish
  before the scope ends.
- **Test-only code:** `#[cfg(test)]` keeps the audit and the repeatable generator out of the shipped program.

**How do you know the audit works?** The same attack runs on an engine with almost no noise, and must succeed. It proves
ε ≥ 4.97 there, against a limit of 1. It catches gross mistakes. It can't prove that the engine is private: that rests on the
maths, and on the tests of the noise and of how much one row can change a score.

## Quality card, data sheet, benchmark (`quality.rs`, `datasheet.rs`, `crates/eval`)

Estimates how good the result is from the noise alone, writes a one-page record, and checks both on public data.

- **Safety by signature again:** `quality_of(&Model)` can't see real rows, so it can't leak them.
- **Workspaces:** code that compares with real rows is in a separate crate, which the browser build doesn't depend on.

**How is the engine kept free of browser code?** A test runs `cargo tree` and fails if a browser or random-number crate
appears in it.

## In the browser (`crates/wasm`)

A thin layer that turns messages from the page into calls to the engine. It decides nothing itself.

- **Ownership across the border:** `Session` holds the real table inside WebAssembly. JavaScript only gets a handle to it.
  `Run::into_csv(self)` takes `self` by value, so the finished file moves out and can't be asked for twice.
- **One source for the types:** `tsify` writes the TypeScript types from the Rust structs. If a field is renamed in Rust,
  the page stops compiling.
- **Cargo features:** the engine only depends on browser tools when its `typescript` feature is on. The benchmark and the
  tests never build them.

**What happens if the browser has no secure randomness?** The run is stopped with an error. Weaker randomness would look
the same on screen, but the promise would be empty.
