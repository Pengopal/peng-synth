import { describe, expect, it } from 'vitest';
import { departments, people, place, shown } from '../../src/scripts/machine';

const LAST = 4;
describe('the picture of how it works', () => {
  it('starts with the real people and ends with only invented ones', () => {
    const visible = (step: number) => people.filter((p) => shown(p, step));
    expect(visible(0)).toHaveLength(24);
    expect(visible(0).every((p) => p.real)).toBe(true);
    expect(visible(LAST)).toHaveLength(departments.reduce((n, d) => n + d.noisy, 0));
  });

  it('stacks exactly as many people as the number above each column says', () => {
    for (const [d, department] of departments.entries()) {
      const stacked = (step: number) => people.filter((p) => p.department === d && shown(p, step)).length;
      expect(stacked(1)).toBe(department.real);
      for (const step of [2, 3]) expect(stacked(step)).toBe(department.noisy);
    }
  });

  it('never puts two people in the same place', () => {
    for (let step = 0; step <= LAST; step++) {
      const spots = people.filter((p) => shown(p, step)).map((p) => place(p, step)).map((s) => `${s.x},${s.y}`);
      expect(new Set(spots).size).toBe(spots.length);
    }
  });
});
