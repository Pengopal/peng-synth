import { game as words } from '../content/landing';
import type { Engine } from '../worker/client';

const OTHERS = 30;
/** The part of the number line on show. Wide enough for nearly all of the noise at the strictest level. */
const FROM = 10;
const TO = 51;
const ROUNDS = 100;

/** A game against the real engine: guess from one noisy count whether Nadia is in the file. */
export function startGame(section: HTMLElement) {
  const find = <T extends HTMLElement>(selector: string) => section.querySelector<T>(selector)!;
  const guesses = [...section.querySelectorAll<HTMLButtonElement>('[data-guess]')];
  const [again, many] = [find<HTMLButtonElement>('[data-again]'), find<HTMLButtonElement>('[data-many]')];
  const [number, status, score, wall] = [find('.game__count output'), find('[role=status]'), find('.game__score'), find('.game__hundred')];
  const [slider, levelName] = [find<HTMLInputElement>('input'), find('.game__name')];
  const [now, past] = [find('.line__now'), find('.line__past')];
  const levels: { epsilon: number; name: string }[] = JSON.parse(find('.game__board').dataset.levels!);
  const level = () => levels[Number(slider.value)]!;

  const across = (n: number) => `${((Math.min(TO, Math.max(FROM, n)) - FROM) / (TO - FROM)) * 100}%`;
  find('.line__tick--without').style.left = across(OTHERS);
  find('.line__tick--with').style.left = across(OTHERS + 1);

  let engine: Engine | undefined;
  let wasIn = false;
  let latest = 0;
  let [right, played] = [0, 0];

  const flip = () => crypto.getRandomValues(new Uint8Array(1))[0]! % 2 === 1;

  async function publish() {
    [...guesses, again, many].forEach((b) => (b.disabled = true));
    const turn = ++latest;
    const truth = flip();
    const { counts } = await engine!.publish(OTHERS + Number(truth), level().epsilon, 1);
    // The slider can ask again before this answer arrives.
    if (turn !== latest) return;
    wasIn = truth;
    if (now.hasAttribute('data-on')) {
      const mark = document.createElement('i');
      mark.style.left = now.style.left;
      past.append(mark);
      if (past.children.length > 30) past.firstElementChild!.remove();
    }
    number.textContent = String(counts[0]).replace('-', '−');
    now.style.left = across(counts[0]!);
    now.toggleAttribute('data-on', true);
    [...guesses, again, many].forEach((b) => (b.disabled = false));
    guesses.forEach((b) => (b.hidden = false));
    again.hidden = true;
  }

  guesses.forEach((button) =>
    button.addEventListener('click', () => {
      const won = (button.dataset.guess === 'in') === wasIn;
      played++;
      if (won) right++;
      status.textContent = words.result(won, wasIn);
      score.textContent = words.score(right, played);
      guesses.forEach((b) => (b.hidden = true));
      again.hidden = false;
      again.focus({ preventScroll: true });
    }),
  );
  again.addEventListener('click', async () => {
    status.textContent = words.start;
    wall.hidden = true;
    await publish();
    guesses[0]!.focus({ preventScroll: true });
  });

  // The best strategy there is: say she's in whenever the count is closer to 31 than to 30.
  many.addEventListener('click', async () => {
    many.disabled = true;
    const [without, withHer] = await Promise.all([0, 1].map((n) => engine!.publish(OTHERS + n, level().epsilon, ROUNDS)));
    const wins = Array.from({ length: ROUNDS }, (_, i) => {
      const truth = flip();
      return (truth ? withHer : without)!.counts[i]! > OTHERS + 0.5 === truth;
    });
    // Dark lines first, so that how many there are can be seen without counting.
    const won = wins.filter(Boolean).length;
    [...wall.children].forEach((line, i) => line.toggleAttribute('data-right', i < won));
    wall.hidden = false;
    score.textContent = '';
    status.textContent = words.hundred(won, Math.ceil(without!.worstCaseGuess * 100));
    many.disabled = false;
  });

  slider.addEventListener('input', () => {
    levelName.textContent = slider.ariaValueText = level().name;
    past.replaceChildren();
    now.removeAttribute('data-on');
    [right, played] = [0, 0];
    score.textContent = '';
    status.textContent = words.start;
    wall.hidden = true;
    if (engine) void publish();
  });

  // The engine is large, so it loads only when the reader is nearly here.
  const near = new IntersectionObserver(
    async (seen) => {
      if (!seen.some((s) => s.isIntersecting)) return;
      near.disconnect();
      engine = new (await import('../worker/client')).Engine();
      await publish();
    },
    { rootMargin: '600px 0px' },
  );
  near.observe(section);
}
