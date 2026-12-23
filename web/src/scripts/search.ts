import { count, part } from '../content/landing';

type Side = 'real' | 'synthetic';
const START = 700;
const BEAT = 950;

/** The search for Nadia. It plays itself once, then belongs to the visitor. */
export function startSearch(hero: HTMLElement) {
  const facts = [...hero.querySelectorAll<HTMLInputElement>('.find input')];
  const rows = [...hero.querySelectorAll<HTMLTableRowElement>('tbody tr')];
  const status = hero.querySelector('[role=status]')!;
  const answer = hero.querySelector<HTMLElement>('.find__answer--part')!;
  const counts: Record<Side, number[]> = { real: JSON.parse(hero.dataset.real!), synthetic: JSON.parse(hero.dataset.synthetic!) };
  const every = 2 ** facts.length - 1;
  const side = () => hero.querySelector<HTMLInputElement>('[name=file]:checked')!.value as Side;

  function show(moving: boolean) {
    const asked = facts.reduce((mask, f, i) => mask | (f.checked ? 1 << i : 0), 0);
    const visible = side();
    for (const row of rows) {
      const known = Number(row.dataset.facts);
      const fits = (known & asked) === asked;
      const moves = moving && row.closest('table')!.classList.contains(`rows--${visible}`);
      const wasOut = row.classList.contains('out');
      const open = asked === every && fits;
      row.classList.toggle('falls', moves && !fits && !wasOut);
      row.classList.toggle('opens', moves && open && !row.classList.contains('open'));
      row.classList.toggle('out', !fits);
      row.classList.toggle('open', open);
      row.ariaHidden = open ? null : 'true';
    }
    for (const cell of hero.querySelectorAll<HTMLElement>('.find__left[data-step]')) {
      const step = Number(cell.dataset.step);
      const soFar = asked & (2 ** (step + 1) - 1);
      cell.textContent = facts[step]!.checked ? count(counts[cell.dataset.side as Side][soFar]!) : '';
    }
    const left = counts[side()][asked]!;
    const words = part(left, asked === 0);
    hero.toggleAttribute('data-part', asked !== every);
    answer.hidden = asked === every;
    answer.querySelector('strong')!.textContent = words.lead;
    answer.querySelector('span')!.textContent = words.then;
    return `${count(left)} ${left === 1 ? 'row fits' : 'rows fit'}.`;
  }

  let timer = 0;
  const say = () => (status.textContent = show(true));
  hero.addEventListener('change', () => {
    clearTimeout(timer);
    say();
  });
  // Any touch means the visitor has taken over, so finish the opening at once rather than fight them.
  const finish = () => {
    if (!timer) return;
    clearTimeout(timer);
    timer = 0;
    facts.forEach((f) => (f.checked = true));
    show(false);
  };
  hero.addEventListener('pointerdown', finish, { once: true });
  hero.addEventListener('keydown', finish, { once: true });

  facts.forEach((f) => (f.disabled = false));
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
    facts.forEach((f) => (f.checked = true));
    show(false);
  } else {
    facts.forEach((f) => (f.checked = false));
    show(false);
    const tick = (i: number) => {
      if (i === facts.length) return void (timer = 0);
      facts[i]!.checked = true;
      show(true);
      timer = window.setTimeout(tick, BEAT, i + 1);
    };
    timer = window.setTimeout(tick, START, 0);
  }
  hero.dataset.ready = '';
}
