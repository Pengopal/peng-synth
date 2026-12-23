import { describe, expect, test } from 'vitest';
import { initial, reduce, rowsWanted, type Action, type State } from '../../src/components/tool/state';
import { explain } from '../../src/content/tool';
import type { ColumnSpec, Overview } from '../../src/worker/generated/peng_synth';
import type { Result } from '../../src/worker/protocol';

const spec = (name: string, role: ColumnSpec['role']): ColumnSpec => ({
  name, role, decimals: 0, range: null, publicValues: null, fake: null, dateFormat: null,
});
const overview = (fileName: string): Overview => ({
  fileName,
  rows: 2000,
  plan: { columns: [spec('job', 'category'), spec('age', 'number')], person: null },
  readings: [[spec('job', 'category'), spec('job', 'drop')], [spec('age', 'category'), spec('age', 'number')]],
  examples: [['nurse'], ['30']],
  gaps: [0, 0],
  almostNumbers: [false, false],
  namesLookLikeData: true,
});
const result = { summary: {}, total: { epsilon: 3, delta: 1e-6 } } as Result;
const after = (...actions: Action[]): State => actions.reduce(reduce, initial);
const opened: Action[] = [{ type: 'opening', name: 'a.csv' }, { type: 'opened', key: 'a', overview: overview('a.csv') }];

test('opening a file moves on to its columns', () => {
  const s = after(...opened);
  expect([s.step, s.busy, s.plan?.columns.length]).toEqual(['columns', null, 2]);
});

test('a file that cannot be read leaves the first step ready for another', () => {
  const s = after({ type: 'opening', name: 'a.csv' }, { type: 'failed', error: 'not-utf8' });
  expect([s.step, s.busy, s.error]).toEqual(['file', null, 'not-utf8']);
  expect(after({ type: 'opening', name: 'a' }, { type: 'failed', error: 'empty' }, { type: 'opening', name: 'b' }).error).toBeNull();
});

test('a new file clears everything about the old one', () => {
  const s = after(...opened, { type: 'finished', epsilon: 3, result }, { type: 'opening', name: 'b.csv' });
  expect([s.file, s.plan, s.result]).toEqual([null, null, null]);
});

test('every finished run on a file is remembered, even after opening it again', () => {
  const s = after(...opened, { type: 'finished', epsilon: 3, result }, ...opened, { type: 'finished', epsilon: 1, result });
  expect(s.runs).toEqual({ a: [3, 1] });
  expect(after(...opened, { type: 'running' }, { type: 'stopped' }).runs).toEqual({});
});

test('changing a column replaces its whole description', () => {
  const s = after(...opened, { type: 'column', index: 0, spec: spec('job', 'drop') });
  expect(s.plan?.columns.map((c) => c.role)).toEqual(['drop', 'number']);
});

test('an engine that will not start leaves nothing open', () => {
  const s = after(...opened, { type: 'failed', error: 'no-engine' });
  expect([s.step, s.file, s.plan]).toEqual(['file', null, null]);
});

test('the question about column names is asked once', () => {
  const s = after(...opened, { type: 'namesAreFine' }, { type: 'go', step: 'privacy' }, { type: 'go', step: 'columns' });
  expect(s.file?.overview.namesLookLikeData).toBe(false);
});

test('a result is out of date once the plan changes', () => {
  const s = after(...opened, { type: 'finished', epsilon: 3, result }, { type: 'column', index: 0, spec: spec('job', 'drop') });
  expect(s.result).toBeNull();
});

describe('how many rows', () => {
  const wanted = (text: string) => rowsWanted({ exact: true, text });
  test('about the same needs no number', () => expect(rowsWanted({ exact: false, text: 'x' })).toEqual({ ok: true, rows: null }));
  test.each([['1', 1], ['100,000', 100_000], [' 500000 ', 500_000]])('%s is fine', (text, rows) =>
    expect(wanted(text)).toEqual({ ok: true, rows }));
  test.each(['', '0', '500001', '1.5', '-3', 'ten', '1e3'])('"%s" is not', (text) => expect(wanted(text).ok).toBe(false));
});

test('every problem is explained in words, with what to do about it', () => {
  for (const code of ['empty', 'no-rows', 'too-big', 'too-many-rows', 'too-many-columns', 'not-utf8', 'arithmetic', 'crashed', 'no-engine', 'no-randomness']) {
    expect(explain(code)).toMatch(/^[A-Z].+\.$/);
    expect(explain(code)).not.toMatch(/went wrong/);
  }
  expect(explain('malformed: line 17')).toContain('line 17');
  expect(explain('bad-plan: keep at least one column')).toBe('Keep at least one column.');
  expect(explain('something odd')).toMatch(/went wrong/);
});
