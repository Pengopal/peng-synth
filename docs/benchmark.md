# Benchmark

How useful the synthetic data is, measured on the public [UCI Adult](https://archive.ics.uci.edu/dataset/2/adult)
census dataset. This compares with real rows, so it only ever runs on public data, during development.

Trained on 29305 real rows and tested on 19537 others. Each line is the average of 5 runs.

| Privacy | ε | Usefulness (F1) | F1 without links | Columns match | Pairs match | Pairs kept | Expected error | True error | Seconds |
|---|---|---|---|---|---|---|---|---|---|
| Real data | – | 0.792 | | 100% | 100% | | | | |
| Strict | 1 | 0.748 | 0.432 | 98.4% | 94.8% | 32.4 | 1.33% | 0.98% | 0.2 |
| Balanced | 3 | 0.779 | 0.432 | 99.4% | 97.1% | 50.2 | 0.60% | 0.40% | 0.3 |
| Detailed | 8 | 0.781 | 0.432 | 99.7% | 97.4% | 61.6 | 0.25% | 0.24% | 0.4 |

- More budget never makes results worse: pass
- Keeping links beats not keeping them: pass
- The quality card's estimate is within a factor of 2: pass

**Reading the table**

- **Usefulness:** a model learns to predict income from the synthetic rows, then is scored on real people it hasn't seen
  (macro F1, higher is better). "Real data" is the same model trained on real rows, the best that can be expected.
- **Without links:** the same synthetic rows with each column shuffled on its own.
- **Columns match, pairs match:** the share of rows that would not have to move for the two tables to agree.
- **Expected error, true error:** what the quality card predicts from the noise alone, and what it turned out to be.
- **Seconds:** natively compiled, on a desktop PC. The browser is slower.

This is one dataset. Results on yours will differ, above all if it is small.

**Run it again:** download Adult as a CSV with a header row, then:

```
cargo run --release -p peng-synth-eval -- benchmark --data data/adult.csv
```

The command fails if any of the three checks fails.
