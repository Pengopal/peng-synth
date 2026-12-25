// The numbers on the Method page. The engine works out the first file, and the benchmark writes the second, so nothing
// here is typed in by hand.
import data from './method-data.json';
import benchmark from '../../../docs/benchmark.md?raw';
import { levels as names } from './tool';

const percent = (part: number) => `${Math.round(part * 100)}%`;

export const levels = data.levels.map((l) => ({
  name: names.find((n) => n.epsilon === l.epsilon)!.name,
  epsilon: l.epsilon,
  rho: l.rho.toFixed(6),
  // Rounded up, so that it never promises more than is true.
  guess: Math.ceil(l.worstCaseGuess * 100),
  group: Math.ceil(l.smallestGroup),
}));

export const example = { columns: data.columns, twice: data.twice.epsilon.toFixed(2), pairsWithoutRanges: percent(data.pairsWithoutRanges) };

/** Every step in order. The ones that look at real rows cost part of the budget. */
export const steps = [
  { name: 'Limit each person’s rows', share: null, text: 'For repeated records, PengSynth randomly keeps up to five rows per person by default. You can change the limit. Rows without an ID are excluded. Higher limits require more noise.' },
  { name: 'Estimate numeric and date ranges', share: percent(data.shares.ranges), text: 'The true smallest and largest values would give away the most extreme person, so it finds a range with noisy counts instead.' },
  { name: 'Count each column', share: percent(data.shares.columns), text: 'Count how often each value appears. Values that too few people share are folded into “Other”.' },
  { name: 'Select related columns', share: percent(data.shares.choosing), text: 'Every pair gets a noisy score for how closely it’s linked. A pair is kept only if its link is worth the noise it adds to the others.' },
  { name: 'Count the chosen pairs', share: percent(data.shares.pairs), text: 'Count combinations of values, such as age and diagnosis. Most of the budget goes here, because links are what make the result useful.' },
  { name: 'Make the counts agree', share: null, text: 'Noise can produce negative counts or conflicting totals. PengSynth reconciles them using the noisy counts alone.' },
  { name: 'Generate synthetic rows', share: null, text: 'Random rows are adjusted until their counts match the noisy ones. Names, emails and IDs are made up without looking at yours.' },
];

/** The rows of the table in docs/benchmark.md, by name. */
const measured = new Map(
  benchmark
    .split(/\r?\n/)
    .filter((line) => line.startsWith('|'))
    .map((line) => line.split('|').slice(1, -1).map((cell) => cell.trim()))
    .map(([name = '', , f1 = '', withoutLinks = '', columns = '', pairs = '']) => [name, { f1, withoutLinks, columns, pairs }]),
);
const row = (name: string) => {
  const found = measured.get(name);
  if (!found) throw new Error(`docs/benchmark.md has no row called ${name}`);
  return { name, ...found };
};
export const results = [row('Real data'), ...levels.map((l) => row(l.name))];
export const withoutLinks = row('Strict').withoutLinks;
