import type { Advice, FakeKind, Rating, Role, Stage } from '../worker/generated/peng_synth';

export const steps = { file: 'File', columns: 'Columns', privacy: 'Privacy', result: 'Result' } as const;

export const roles: Record<Role, string> = {
  category: 'Category',
  number: 'Number',
  date: 'Date',
  identifier: 'Names or IDs',
  drop: 'Leave out',
};

/** What happens to a column, shown beside the choice. */
export const outcomes: Record<Role, string> = {
  category: 'Common values stay. Rare ones become “Other”.',
  number: 'New numbers that follow the same spread.',
  date: 'New dates that follow the same spread. Times of day are left out.',
  identifier: 'Invented from scratch. The real values are never copied.',
  drop: 'Not in the new file.',
};

export const fakes: Record<FakeKind, string> = {
  sequence: 'Numbers: 1, 2, 3…',
  name: 'Made-up names',
  email: 'Made-up emails',
  phone: 'Made-up phone numbers',
  uuid: 'Random IDs (UUID)',
};

export const levels = [
  { id: 'strict', epsilon: 1, name: 'Strict', use: 'Health, money, or anything you’d hate to see leaked.' },
  { id: 'balanced', epsilon: 3, name: 'Balanced', use: 'A good fit for most files.' },
  { id: 'detailed', epsilon: 8, name: 'Detailed', use: 'Sharper patterns, for data that isn’t sensitive.' },
] as const;
export type LevelId = (typeof levels)[number]['id'];

export const stages: Record<Stage, string> = {
  readingColumns: 'Reading the columns',
  addingNoise: 'Adding noise',
  choosingLinks: 'Finding which columns go together',
  buildingRows: 'Inventing rows',
};

export const ratings: Record<Rating, string> = { close: 'Close', fair: 'Fair', rough: 'Rough' };

export const advice: Record<Advice, string> = {
  moreRows: 'Start from a file with more rows.',
  lessStrict: 'Choose a less strict privacy level.',
  fewerColumns: 'Leave out columns you don’t need. The rest share the noise.',
  markPublic: 'Give a public range or list of values where there is one.',
};

const problems: Record<string, string> = {
  empty: 'This file is empty. Choose one with column names and rows.',
  'no-rows': 'This file has column names but no rows. Choose one with data in it.',
  'too-big': 'This file is over 100 MB. Try a smaller part of it.',
  'too-many-rows': 'This file has more than 500,000 rows. Try a smaller part of it.',
  'too-many-columns': 'This file has more than 50 columns. Remove the ones you don’t need and try again.',
  'not-utf8': 'This doesn’t look like a CSV text file. In Excel, choose Save As, then “CSV UTF-8”, and add that file.',
  arithmetic: 'The numbers grew too large to keep the privacy guarantee, so we stopped. Try fewer columns.',
  crashed: 'The engine stopped, most likely because this file needs more memory than the browser allows. Try a smaller file.',
  'no-engine': 'The engine couldn’t load. Check your connection, reload the page, then add your file again.',
  'no-randomness': 'Your browser couldn’t supply secure random numbers, so there’d be no privacy. Try another browser.',
};

/** Turns an engine error into something a person can act on. */
export function explain(error: string): string {
  const [code = '', detail = ''] = error.split(/: (.*)/s);
  if (code === 'malformed') {
    return `Something is wrong at ${detail}. It has more values than there are columns, often because of a missing quote mark.`;
  }
  if (code === 'open-quote') return `A quote mark at ${detail} never closes, so the rest of the file can’t be read. Fix it, then add the file again.`;
  if (code === 'bad-plan' && detail) return `${detail.charAt(0).toUpperCase()}${detail.slice(1)}.`;
  return problems[code] ?? 'Something went wrong. Add the file again, and if it keeps happening, try another browser.';
}
