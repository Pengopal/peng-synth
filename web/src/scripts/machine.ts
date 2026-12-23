// The picture of how the engine works. Every block is one person, and `place` says where they are at each step:
// 0 rows of a file, 1 stacked into counts, 2 counts with noise, 3 the real people gone, 4 rows of a new file.

export const SIZE = { width: 640, height: 500 };
export const BLOCK = { width: 84, height: 13 };

/** A small example. The noise is typical of the Balanced level on a single count. */
export const departments = [
  { name: 'General', real: 8, noisy: 9 },
  { name: 'Orthopedics', real: 6, noisy: 5 },
  { name: 'Cardiology', real: 5, noisy: 7 },
  { name: 'Mental health', real: 3, noisy: 2 },
  { name: 'Maternity', real: 2, noisy: 3 },
];
export const columnX = (d: number) => 14 + d * 127;
export const FLOOR = 372;
export const STACK = 26;
const CELL = 196;

export interface Person {
  department: number;
  /** Position in the department's stack, from the floor up. */
  stack: number;
  real: boolean;
  /** Row in the first table, or in the new one. */
  row: number;
  newRow: number;
}

const total = (key: 'real' | 'noisy') => departments.reduce((n, d) => n + d[key], 0);
/** Shuffles 0…n-1 in a fixed way. The step shares no factor with n, so nothing repeats. */
const mixed = (i: number, n: number, step: number) => (i * step + 3) % n;

let realSoFar = 0;
let madeSoFar = 0;
export const people: Person[] = departments.flatMap((d, department) =>
  Array.from({ length: Math.max(d.real, d.noisy) }, (_, stack) => ({
    department,
    stack,
    real: stack < d.real,
    row: stack < d.real ? mixed(realSoFar++, total('real'), 7) : -1,
    newRow: stack < d.noisy ? mixed(madeSoFar++, total('noisy'), 11) : -1,
  })),
);

export function shown(p: Person, step: number): boolean {
  return step < 2 ? p.real : p.newRow >= 0;
}

export function place(p: Person, step: number): { x: number; y: number } {
  if (step === 0 && p.real) return { x: CELL, y: 14 + p.row * 20 };
  if (step === 4 && p.newRow >= 0) return { x: CELL, y: 14 + p.newRow * 18.5 };
  return { x: columnX(p.department), y: FLOOR - (p.stack + 1) * STACK };
}

/** Moves the picture to a step. */
export function runMachine(section: HTMLElement) {
  const stage = section.querySelector<SVGElement>('.machine')!;
  const blocks = [...stage.querySelectorAll<SVGGElement>('.block')];
  const steps = [...section.querySelectorAll<HTMLElement>('[data-to]')];

  function go(step: number) {
    stage.dataset.step = String(step);
    steps.forEach((s, i) => s.toggleAttribute('data-now', i === step));
    people.forEach((p, i) => {
      const block = blocks[i]!;
      const from = place(p, p.real ? 0 : 1);
      const to = place(p, step);
      block.style.transitionDelay = `${(i * 14) % 260}ms`;
      block.style.transform = `translate(${to.x - from.x}px, ${to.y - from.y}px)`;
      block.classList.toggle('away', !shown(p, step));
    });
  }
  // The step that crosses the middle of the screen is the current one.
  const watcher = new IntersectionObserver(
    (seen) => seen.filter((s) => s.isIntersecting).forEach((s) => go(steps.indexOf(s.target as HTMLElement))),
    { rootMargin: '-55% 0px -45% 0px' },
  );
  steps.forEach((s) => watcher.observe(s));
}
