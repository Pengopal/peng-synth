# PengSynth design

**Status:** proposed, awaiting approval
**Date:** 2026-12-22
**Working name:** PengSynth, at `synth.pengopal.com` (both easy to change before launch)

## What it is

A web page that turns a CSV of real people into a CSV of invented people with the same patterns. Everything runs in
the browser tab. The file is never uploaded, because there is no server to upload it to.

**Who it's for:** someone who needs realistic data for a test environment, a vendor, a demo or a class, and can't hand
over the real records.

**Why it matters:** removing names doesn't make data anonymous. A few ordinary facts are often enough to find one
person's row. Synthetic data made without a privacy guarantee has the same problem, because a generator can memorise
and repeat unusual people. PengSynth uses differential privacy, which puts a mathematical limit on what the output can
reveal about any one person.

## Goals

- Drop a CSV, get a synthetic CSV you can hand to anyone, with no account and no install.
- Three decisions at most: are the columns right, how private, how many rows. Good defaults for all three.
- Everything on the results page is safe to share. There is nothing the user has to remember to keep back.
- A privacy guarantee that is true, stated in words a non-specialist understands.
- A landing page that makes the risk obvious in ten seconds by letting the visitor carry out the attack.
- Visitors can check the "nothing is uploaded" claim for themselves.

## How people will use it

| Who | What they do | What the design gives them |
|---|---|---|
| A developer filling a test database | Drops an export, asks for 100,000 rows from 8,000 | Any output size; same column names and order, and dates and decimals written the same way |
| Someone sending data to a vendor | Drops a file, sends the result with proof of how it was made | A one-page data sheet to attach |
| Someone preparing a demo or class | Wants believable names and values | Invented names, emails and IDs in place of real ones |
| Someone curious or sceptical | Tries it without their own data | A built-in sample, and a page that works with Wi-Fi off |

## Non-goals (version 1)

- Any score or chart that compares the output with the real data. It would be calculated from real records, so it could
  leak them.
- Linked tables (such as stores and their sales), free-text generation, time series, Excel files.
- Language-model generators. They need a GPU, and most give no guarantee.
- Accounts, saved projects, an API.

## Anti-goals

It has failed, even if it works, if it claims more privacy than it delivers, if any part of the user's data leaves the
tab, or if the landing page scares people with claims it can't source.

## The method

The method follows a published paper, PrivSyn (Zhang et al., USENIX Security 2021), and everything is written from scratch.
Two mistakes would quietly break the guarantee: a step that adds almost no noise, and number ranges taken straight from
the real data. The tests are designed to catch both.

## Approaches

| | A. Rust compiled to WebAssembly (chosen) | B. TypeScript | C. Python in the browser (Pyodide) |
|---|---|---|---|
| First load | Small, and only on the tool page | Smallest | Tens of MB before anything runs |
| Privacy code | Strict types; 128-bit integers for exact noise; exporting real rows is a compile error | Works, but its type checks are easier to bypass | Works, but type checks are optional |
| Speed | Fastest | Fast enough | Slowest |
| Upkeep | Two languages, one extra build step | One language | Two languages |
| For the owner | A real Rust project to show | Nothing new | Nothing new |

The owner chose A, partly to gain and show Rust experience. TypeScript would also have worked. Rust earns its place in
the part that matters most: real and synthetic tables are different types, and the export function accepts only the
synthetic one, so code that tried to export real rows wouldn't compile.

**The catch we checked:** browsers normally download WebAssembly with a network request, and our no-uploads rule blocks
those. Building the engine into the worker's script avoids it. A trial in Chrome confirmed that this works with all outgoing
connections blocked.

**Split:** Rust does all the data and privacy work, as a library with no browser code. TypeScript only draws the
interface.

**Algorithm:** PrivSyn, over MST and AIM. It handles many overlapping column pairs without a graphical-model library,
which would have to be written too.

**Reviewed 2026-12-23, and the owner kept PrivSyn.** Published tests put AIM and PrivMRF ahead on quality
([Chen et al., 2025](https://arxiv.org/abs/2504.14061)), but AIM takes minutes and its memory use grows quickly, which
suits a browser badly. The privacy promise is the same for any correct method at the same ε and δ. On Adult our engine
loses about 4 points of F1 on Strict and 1 on Balanced against real data. We haven't run AIM on our own test, so the
site and README must not call the method the best or the most accurate.

**Site:** Astro for a landing page that is plain HTML, with the tool as a React
island. It takes its colours, type and spacing from pengopal.com. It deploys as static files to Cloudflare, like
PengLift.

## The landing page

Headline: **Share the data. Not the people in it.**

```
┌──────────────────────────────────────────────────────────────────┐
│ PengSynth                      How it works   Method   [Open tool]│
│                                                                  │
│ Share the data.             ┌─ clinic_visits.csv · names removed ┐│
│ Not the people in it.       │ Postcode  Born  Sex   Diagnosis    ││
│                             │ ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒   ││
│ Turn a CSV of real people   │ M4C       1987  F     ████████     ││
│ into invented ones, in      │ ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒   ││
│ your browser.               └────────────────────────────────────┘│
│                             What do you know about Nadia?         │
│ [Try it with your CSV]      [Lives in M4C] [Born 1987] [Woman]    │
│ [Use sample data]           20,000 rows → 214 → 9 → 1             │
└──────────────────────────────────────────────────────────────────┘
```

(The row counts in the sketch are placeholders; the page shows the real counts.)

1. **Hero: find Nadia.** The table is the hero. Each fact the visitor clicks makes the rows that don't match fall away,
   until one is left and it shows a diagnosis. A switch then runs the same search on the synthetic copy. Any rows that
   match belong to nobody, and the page says so. Nadia and the whole dataset are fictional and labelled as such.
2. **It has happened before.** Three cases, each with its source linked:
   - Netflix, 2008: eight film ratings and rough dates were enough to single out 99% of the records (Narayanan and
     Shmatikov).
   - US census data: ZIP code, birth date and sex alone single out 63% (Golle, 2006) to 87% (Sweeney, 2000) of people.
   - 2019: a statistical model estimated that 15 basic facts would correctly re-identify 99.98% of Americans in any
     dataset (Rocher et al.).
3. **Why "synthetic" isn't enough.** A generator can copy its unusual rows. Common "is it too similar?" checks miss
   this and can leak data themselves: one attack recovered 78–100% of outlier records that had passed them (Ganev and
   De Cristofaro).
4. **How the noise works.** One chart and one privacy slider. The visitor adds or removes Nadia and sees that the
   result barely changes.
5. **Check it yourself.** Turn off your Wi-Fi and run it. Links to the source code and the browser rule that blocks
   uploads.
6. **What it can't do.** The limits below, in plain words.
7. Open the tool.

**Look:** the Pengopal system (Inter, JetBrains Mono for data, deep navy, opal mosaic as the only ornament), light and
dark. One big idea, the table, and lots of space around it. Motion only where it explains something: rows falling away,
noise settling. With reduced motion on, the end states show immediately.

## The tool (`/app`)

One page, four steps, with a persistent line: "Your file is in this tab only."

1. **Add your data.** Drop a CSV or use the sample. Limits: 100 MB, 500,000 rows, 50 columns.
2. **Check the columns.** Each gets a guessed type: category, number, date, identifier or leave out. Names, emails,
   phones and IDs become identifiers. They are never modelled; new fakes are invented. One question covers everyone:
   "Can the same person appear in more than one row?" If yes, pick the column that identifies them and how many of
   their rows to keep (default 5).
3. **Choose the privacy level.** The rows below. The number for an attacker who already knows everyone else's row is
   shown, not hidden:

   | Level | ε | An expert attacker's 50/50 guess that you're in the file is right at most |
   |---|---|---|
   | Strict | 1 | 55 times in 100 |
   | Balanced (default) | 3 | 64 times in 100 |
   | Detailed | 8 | 84 times in 100 |

   "How many rows?" sits beside it, set to "About the same as my file". The exact size of the real file is private too,
   so the output is slightly off on purpose. Or type any number from 1 to 500,000.
4. **Download.** Everything here is safe to share:
   - a preview of the synthetic rows and a small chart for each synthetic column;
   - `<name>-synthetic.csv`;
   - a data sheet (one HTML page): ε, δ, method, column types, and the quality card.

### The quality card

People still need to know whether the result is any good. The card answers that without looking at the real data again.
It uses only the noise levels the tool chose and results that were already made private, so it reveals nothing new.

- **Each column:** the error expected from the noise, shown as Close (under 5%), Fair (under 15%) or Rough.
- **Links between columns:** which pairs were kept, with the same rating.
- **Small groups merged:** which columns now contain "Other".
- **If it's Rough:** what would help: more rows, fewer columns, marking values as public, or a less strict level.

The card estimates the error from noise; it can't measure everything, and says so. We check the estimates in development, on public datasets, where comparing
with the real rows harms nobody.

## The guarantee

(ε, δ)-differential privacy with δ = 10⁻⁶, for adding or removing one person. Tracked as ρ-zCDP and converted once.

- δ is split evenly: δ_c = 5×10⁻⁷ for the conversion, δ_k = 5×10⁻⁷ for revealing categories.
- ρ = (√(ε + ln(1/δ_c)) − √ln(1/δ_c))². ε = 1, 3, 8 give ρ = 0.016662, 0.140859, 0.874797.
- Worst-case guess = (1 + √(ρ/2) + δ) / 2, from Pinsker's inequality.
- ρ is spent on: number ranges 5%, single columns 20%, choosing pairs 10%, pairs 65%. If no range needs finding, that
  5% goes to pairs.
- Counting noise is exact discrete Gaussian (Canonne, Kamath and Steinke 2020), driven by the browser's cryptographic
  random generator. Ordinary floating-point noise has known attacks.
- Pair choice scores each pair by how far it is from independent. One row changes that score by less than 4 (checked by
  hand and by 200,000 random trials, largest change 3.97).
- With k rows allowed per person, every sensitivity is multiplied by k.

**Small groups disappear on purpose.** A category appears in the output only if its noisy count clears a threshold;
otherwise it becomes "Other". For 15 columns the threshold is about 258 rows at Strict, 90 at Balanced and 37 at
Detailed. A user can mark a column's values as public knowledge (such as provinces) to keep them all.

**Every run counts.** Several versions together reveal more than one. The tool adds up every
run on a file in this session and shows the total: two Balanced runs come to ε = 4.33, δ = 1.5×10⁻⁶.

**Assumptions, stated on the Method page:** column names, column types, decimal places and anything the user marks as
public are treated as public. The guarantee covers people, not company secrets such as total sales. If one person appears
in several rows and the user says they don't, the guarantee is weaker.

## Limits we tell people about

- Under about 1,000 rows, the output is mostly noise. The tool warns before generating.
- It keeps patterns between pairs of columns. Subtler three-way patterns are lost, and so are rare people. That is the
  trade.
- Synthetic data is not automatically outside privacy law. This isn't legal advice.
- A malicious browser extension can read any page, including this one.

## Keeping the data in the tab

- No backend. No analytics or third-party scripts in the tool. The home and Method pages count visits with Cloudflare Web
  Analytics, which the owner asked for on 2026-12-23.
- A Content Security Policy with `connect-src 'none'` (on the two counted pages, only the visit counter's address), sent both in the page and as a header, so the browser refuses
  page requests, sockets and beacons.
- Nothing is written to cookies, local storage or IndexedDB. Closing the tab erases everything.
- Automated tests run the whole flow with the network off and fail on any request after load.

## Done means

- A file the size of Adult (about 30,000 rows, 15 columns) finishes in under 15 seconds in the browser on this PC.
- On Adult, averaged over 5 runs, usefulness doesn't fall as ε goes 1 → 3 → 8, and always beats a version that ignores
  links between columns.
- The quality card's estimated column error is within a factor of 2 of the true error on public test datasets.
- A one-of-a-kind value in the input never appears in the output across the test runs.
- Keyboard and screen-reader usable, no axe violations, works at 375 px wide. Landing page scores 95+ in Lighthouse
  for performance and accessibility.

- The owner can explain every part of the Rust, helped by notes written alongside it (`docs/rust-notes.md`).

## Left to the builder

Component breakdown, chart drawing, exact microcopy beyond what's quoted here, the fictional sample's contents.
