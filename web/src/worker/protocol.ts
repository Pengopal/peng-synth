import type { Listed, Overview, Plan, Published, Stage, Summary, Total, Level } from './generated/peng_synth';

/** What the page can ask the engine to do. */
export interface Requests {
  /** `named` is false if the first row of the file is already data. */
  load: { ask: { source: File | 'sample'; named: boolean }; answer: Overview };
  values: { ask: string; answer: Listed | null };
  levels: { ask: { plan: Plan; epsilons: number[] }; answer: Level[] };
  /** One count with noise added, several times over. Needs no file. */
  publish: { ask: { count: number; epsilon: number; times: number }; answer: Published };
  /** `earlier` holds the privacy levels of runs already made from this file. */
  run: { ask: { plan: Plan; epsilon: number; rows: number | null; earlier: number[] }; answer: Result };
}
export type Task = keyof Requests;

export interface Result {
  summary: Summary;
  csv: Uint8Array<ArrayBuffer>;
  /** What this run and the earlier ones add up to. */
  total: Total;
}

export type Ask = { [T in Task]: { id: number; task: T; ask: Requests[T]['ask'] } }[Task];
export type Reply =
  | { id: number; answer: Requests[Task]['answer'] }
  | { id: number; error: string }
  | { id: number; stage: Stage; done: number };
