<div align="center">

<img src="docs/images/logo-card.svg" alt="PengSynth" width="320">

**Turn a CSV of real people into a CSV of invented ones, with a mathematical limit on what it can reveal about anyone.
It runs in your browser, and nothing is uploaded.**

<sub><b>Built with</b></sub><br>
[![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![WebAssembly](https://img.shields.io/badge/WebAssembly-654ff0?logo=webassembly&logoColor=white)](https://webassembly.org)
[![TypeScript](https://img.shields.io/badge/TypeScript-3178c6?logo=typescript&logoColor=white)](https://www.typescriptlang.org)
[![Astro](https://img.shields.io/badge/Astro-bc52ee?logo=astro&logoColor=white)](https://astro.build)
[![React](https://img.shields.io/badge/React-087ea4?logo=react&logoColor=white)](https://react.dev)
[![Playwright](https://img.shields.io/badge/Playwright-2ead33?logo=playwright&logoColor=white)](https://playwright.dev)
[![Cloudflare Workers](https://img.shields.io/badge/Cloudflare_Workers-f38020?logo=cloudflareworkers&logoColor=white)](https://workers.cloudflare.com)

</div>

![Three facts about Nadia narrow 20,000 rows down to one, which shows her diagnosis](docs/images/find-nadia.png)

[The finished file](docs/images/result.png)

## The problem

Taking the names out of a file doesn't hide the people in it. A postcode, a birth year and a sex are often enough to find
one person's row, and then everything else in that row is known too.

Synthetic data sounds like the answer, but a generator that learns straight from real rows can repeat the unusual ones.
Checking afterwards that the copy "isn't too similar" means looking at the real rows again, which can leak them as well.

PengSynth uses **differential privacy** instead. Whether or not any one person is in the file, the result comes out nearly
the same, and "nearly" has a number you choose.

## What you get

- **A synthetic CSV** with the same columns in the same order, and as many rows as you like, up to 500,000. Dates keep their
  layout but lose any time of day.
- **A data sheet**: one page to send along with it, saying how it was made and what is guaranteed.
- **A quality card** that estimates how close each column is, worked out from the noise. It never looks at the real rows
  again, because a comparison could leak them.
- **Invented names, emails, phone numbers and IDs.** The real ones are never copied.

| Level | ε | Someone who knows every other row can tell if you're in the file at most |
|---|---|---|
| Strict | 1 | 55 times in 100 |
| Balanced (default) | 3 | 64 times in 100 |
| Detailed | 8 | 84 times in 100 |

A coin flip is right 50 times in 100. All three have δ = 10⁻⁶.

## What it doesn't do

- **Hide everything.** Column names, column types, decimal places and any values or ranges you mark as public are not
  protected.
- **Work on tiny files.** Under about 1,000 rows, the result is mostly noise.
- **Keep rare people or fine detail.** Small groups become "Other", and patterns across three or more columns can fade.
- **Protect company secrets.** It protects people. A total, such as yearly sales, will still be about right.
- **Settle the law.** Synthetic data isn't automatically outside privacy law.

No outside expert has reviewed the engine yet.

## Nothing leaves the tab

The site has no server to send a file to. The tool has no analytics and no third-party scripts, and it comes with a browser
rule, `connect-src 'none'`, that blocks the connections a page uses to send data. The home and Method pages never open a
file. They count visits with Cloudflare Web Analytics, without cookies, and can't send anything anywhere else. The engine is built into the worker's
script, so the tool keeps working with the network off. Automated tests run the whole flow offline and fail if the page
makes any request.

## The Rust engine

All the privacy code is Rust. TypeScript only draws the interface.

```
crates/engine   The engine. No browser code, no unsafe code, no random-number crate
crates/wasm     A thin layer that connects it to the browser
crates/eval     The benchmark, and the numbers shown on the site. Never shipped
web/            Astro site, with the tool as one React island and the engine in a Web Worker
```

**Why Rust?** Mostly for the types. It's also fast, and has the 128-bit integers that exact noise needs.

- **Exporting real rows doesn't compile.** Real rows are a `RealTable` and invented ones a `SyntheticTable`, and
  `write_csv` only accepts the second. A `compile_fail` test proves it on every build.
- **Some functions can't leak, because they never see real data.** The quality card takes only the finished private
  counts. The function that invents names takes a kind and a number of rows.
- **The noise is exact.** It's a discrete Gaussian worked out in whole numbers with checked arithmetic, since ordinary
  floating-point noise has gaps that attackers have used. An overflow is an error, never a wrong number.
- **Bad input is an error, never a crash.** The linter forbids `unwrap`, `expect` and `panic!` outside tests, and
  indexing everywhere but two files, each with its reason written at the top.

[Notes on the Rust](docs/rust-notes.md) goes through the engine part by part.

### An attack on ourselves

One test plays an attacker who knows every row but one. Over 4,000 runs, it looks for the best way to tell whether the last
person was in the file, and fails if that beats what the level allows. The same attack then runs on an engine with almost
no noise, where it has to succeed, or the first result would mean nothing.

This catches big mistakes, not subtle ones. Those rest on the maths and on separate tests of the noise and of how far one
row can move a score.

## How it works

1. Limit how many rows one person can have, if the file has repeats. Rows with no ID are left out.
2. Find where numbers and dates begin and end, using noisy counts.
3. Count each column with noise, and fold rare values into "Other".
4. Score every pair of columns with noise, and keep the pairs worth their share of the budget.
5. Count those pairs with noise. From here on, no step looks at a real row.
6. Make the noisy tables agree with each other.
7. Adjust random rows until they match, then write them out as values.

Text from your file that a spreadsheet would run as a formula, such as `=HYPERLINK(...)`, gets a leading `'` in the result, so
opening it in Excel only shows the text.

The method is PrivSyn ([Zhang et al., USENIX Security 2021](https://www.usenix.org/conference/usenixsecurity21/presentation/zhang-zhikun)),
with noise from [The Discrete Gaussian for Differential Privacy](https://arxiv.org/abs/2004.00010) (Canonne, Kamath and
Steinke, 2020). Slower methods such as AIM do better in
[published comparisons](https://arxiv.org/abs/2504.14061). PrivSyn is quick and light enough for a browser tab.

### How useful the result is

A model learns from synthetic rows to predict income, then is scored on real people it hasn't seen. Measured on the public
UCI Adult census file, with 29,305 rows, as the average of 5 runs:

| Trained on | F1 |
|---|---|
| Real data | 0.792 |
| Detailed | 0.781 |
| Balanced | 0.779 |
| Strict | 0.748 |
| Strict, without the links between columns | 0.432 |

This is one file, and yours will differ. [The full benchmark](docs/benchmark.md) says how to run it again.

## Run it yourself

You need [Rust](https://rustup.rs) and Node.js 24 or newer. Rust picks up the right version from `rust-toolchain.toml`.

```bash
git clone https://github.com/Pengopal/peng-synth.git
cd peng-synth/web
npm ci
npm run dev
```

| Command | Where | What it does |
|---|---|---|
| `npm run dev` | `web` | Builds the engine and starts the dev server |
| `npm run build` | `web` | Builds the engine and the site into `web/dist` |
| `npm run check` | `web` | Checks the types |
| `npm test` | `web` | Runs the interface's unit tests |
| `npm run test:e2e` | `web` | Tests the built site in Chrome |
| `cargo test --release` | root | Tests the engine, including the attack |

## Deployment

[`web/wrangler.jsonc`](web/wrangler.jsonc) serves `web/dist` as static files on Cloudflare Workers.
[`web/public/_headers`](web/public/_headers) sets the security headers. Scripts and styles are hashed into each page's
policy at build time, so inline `style="…"` attributes are blocked: use classes or SVG attributes.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

- **Bugs and ideas:** open an issue with steps to reproduce, or the problem you want solved. Never attach real data.
- **Security or privacy problems:** don't open a public issue; see [SECURITY.md](SECURITY.md).

## Licence

[MIT](LICENSE) © 2026 Pengopal Technologies.
