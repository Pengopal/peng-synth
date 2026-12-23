import type { ColumnSpec, Overview, Person, Plan, Stage, Total } from '../../worker/generated/peng_synth';
import type { Result } from '../../worker/protocol';
import type { LevelId } from '../../content/tool';

export type Step = 'file' | 'columns' | 'privacy' | 'result';
export interface RowChoice {
  exact: boolean;
  text: string;
}

export interface State {
  step: Step;
  busy: null | { task: 'opening'; name: string } | { task: 'running'; stage: Stage; done: number };
  error: string | null;
  /** `key` tells files apart, so that runs on the same one add up even if it is opened again. */
  file: { key: string; overview: Overview } | null;
  plan: Plan | null;
  level: LevelId;
  rows: RowChoice;
  result: Result | null;
  /** The privacy levels of every finished run, by file. Kept until the tab closes. */
  runs: Record<string, number[]>;
  totals: Record<string, Total>;
}

export type Action =
  | { type: 'opening'; name: string }
  | { type: 'opened'; key: string; overview: Overview }
  | { type: 'failed'; error: string }
  | { type: 'go'; step: Step }
  /** The person says the first row really is column names. */
  | { type: 'namesAreFine' }
  | { type: 'column'; index: number; spec: ColumnSpec }
  | { type: 'person'; person: Person | null }
  | { type: 'level'; level: LevelId }
  | { type: 'rows'; rows: RowChoice }
  | { type: 'running' }
  | { type: 'progress'; stage: Stage; done: number }
  | { type: 'finished'; epsilon: number; result: Result }
  | { type: 'stopped' };

export const initial: State = {
  step: 'file',
  busy: null,
  error: null,
  file: null,
  plan: null,
  level: 'balanced',
  rows: { exact: false, text: '' },
  result: null,
  runs: {},
  totals: {},
};

export function reduce(s: State, a: Action): State {
  switch (a.type) {
    case 'opening':
      return { ...s, step: 'file', file: null, plan: null, result: null, error: null, busy: { task: 'opening', name: a.name } };
    case 'opened':
      return { ...s, step: 'columns', busy: null, file: { key: a.key, overview: a.overview }, plan: a.overview.plan };
    case 'failed': {
      // Without a working engine there is no open file either, so go back to where one can be added.
      const lost = !s.file || ['crashed', 'no-engine', 'no-file'].includes(a.error);
      const reset = lost ? { step: 'file' as const, file: null, plan: null, result: null } : {};
      return { ...s, ...reset, busy: null, error: a.error };
    }
    case 'go':
      return { ...s, step: a.step, error: null };
    case 'namesAreFine':
      return s.file ? { ...s, file: { ...s.file, overview: { ...s.file.overview, namesLookLikeData: false } } } : s;
    case 'column':
      return s.plan ? planned(s, { ...s.plan, columns: s.plan.columns.map((c, i) => (i === a.index ? a.spec : c)) }) : s;
    case 'person':
      return s.plan ? planned(s, { ...s.plan, person: a.person }) : s;
    case 'level':
      return { ...s, level: a.level, error: null };
    case 'rows':
      return { ...s, rows: a.rows, error: null };
    case 'running':
      return { ...s, error: null, busy: { task: 'running', stage: 'readingColumns', done: 0 } };
    case 'progress':
      return s.busy?.task === 'running' ? { ...s, busy: { ...s.busy, stage: a.stage, done: a.done } } : s;
    case 'finished': {
      if (!s.file) return s;
      const { key } = s.file;
      return {
        ...s,
        busy: null,
        step: 'result',
        result: a.result,
        runs: { ...s.runs, [key]: [...(s.runs[key] ?? []), a.epsilon] },
        totals: { ...s.totals, [key]: a.result.total },
      };
    }
    case 'stopped':
      return { ...s, busy: null };
  }
}

/** A result made from the old plan would no longer match what's on screen. */
function planned(s: State, plan: Plan): State {
  return { ...s, plan, result: null, error: null };
}

const MOST_ROWS = 500_000;

/** How many rows to ask for. `null` lets the engine choose about as many as the file has. */
export function rowsWanted({ exact, text }: RowChoice): { ok: true; rows: number | null } | { ok: false } {
  if (!exact) return { ok: true, rows: null };
  const digits = text.trim().replaceAll(',', '');
  const rows = /^\d+$/.test(digits) ? Number(digits) : 0;
  return rows >= 1 && rows <= MOST_ROWS ? { ok: true, rows } : { ok: false };
}
