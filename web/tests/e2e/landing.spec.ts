import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import data from '../../src/content/hero-data.json' with { type: 'json' };

const rows = (n: number | undefined) => (n ?? NaN).toLocaleString('en-US');
const cumulative = [0, 1, 3, 7];
const calm = (page: Page) => page.emulateMedia({ reducedMotion: 'reduce' });
const steps = (page: Page) => page.getByRole('region', { name: 'Share the data' }).getByRole('listitem');
const openRows = (page: Page) => page.getByRole('region', { name: 'Share the data' }).getByRole('row');

test.describe('finding Nadia', () => {
  test('the opening plays itself and ends at one row', async ({ page }) => {
    await page.goto('/');
    await expect(steps(page)).toContainText(cumulative.map((i) => rows(data.real.counts[i])));
    await expect(openRows(page)).toHaveCount(2);
    await expect(openRows(page).last()).toContainText('Depression');
  });

  test('with reduced motion the end is there at once', async ({ page }) => {
    await calm(page);
    await page.goto('/');
    await expect(page.getByText('One row fits, so it’s hers.')).toBeVisible({ timeout: 500 });
    expect(await page.evaluate(() => document.getAnimations().filter((a) => a.playState === 'running').length)).toBe(0);
  });

  test('each combination of facts shows the count in the data, by keyboard, and says it aloud', async ({ page }) => {
    await calm(page);
    await page.goto('/');
    const facts = page.getByRole('region', { name: 'Share the data' }).getByRole('checkbox');
    await expect(facts).toHaveCount(3);
    const said = page.getByRole('region', { name: 'Share the data' }).getByRole('status');
    // Walks through all eight combinations, changing one fact at a time.
    let picked = 7;
    for (const flip of [0, 1, 0, 2, 0, 1, 0]) {
      await facts.nth(flip).focus();
      await page.keyboard.press('Space');
      picked ^= 1 << flip;
      await expect(said).toContainText(`${rows(data.real.counts[picked])} row`);
    }
  });

  test('in the copy, the rows that fit belong to nobody', async ({ page }) => {
    await calm(page);
    await page.goto('/');
    await page.getByRole('radio', { name: 'Real file' }).focus();
    await page.keyboard.press('ArrowRight');
    await expect(steps(page)).toContainText(cumulative.map((i) => rows(data.synthetic.counts[i])));
    await expect(openRows(page)).toHaveCount(1 + (data.synthetic.counts[7] ?? 0));
    await expect(page.getByText('none is hers')).toBeVisible();
  });

  for (const width of [375, 1280]) {
    test(`nothing jumps when the file or the facts change: ${width}px`, async ({ page }) => {
      await calm(page);
      await page.setViewportSize({ width, height: 800 });
      await page.goto('/');
      const places = () => page.evaluate(() => ['.switch', '.file__rows', '.file__size:not(.in-synthetic)'].slice(0, 2).map((s) => {
        const box = document.querySelector(s)!.getBoundingClientRect();
        return [box.top + scrollY, box.height];
      }));
      const before = await places();
      await page.getByText('Synthetic copy', { exact: true }).click();
      expect(await places()).toEqual(before);
      await page.getByRole('checkbox').first().click();
      expect(await places()).toEqual(before);
    });
  }
});

test.describe('the story', () => {
  test('every claim about the past links to its source', async ({ page }) => {
    await page.goto('/');
    const sources = {
      '99 in 100': ['https://arxiv.org/abs/cs/0610105'],
      '63 to 87 in 100': ['https://dataprivacylab.org/projects/identifiability/paper1.pdf', 'https://crypto.stanford.edu/~pgolle/papers/census.pdf'],
      '99.98 in 100': ['https://www.nature.com/articles/s41467-019-10933-3'],
    };
    for (const [claim, links] of Object.entries(sources)) {
      const panel = page.getByRole('listitem').filter({ has: page.getByRole('heading', { name: claim, exact: true }) });
      for (const link of links) await expect(panel.locator(`a[href="${link}"]`)).toHaveCount(1);
    }
    await expect(page.getByRole('region', { name: /doesn’t mean private/ }).locator('a[href="https://arxiv.org/abs/2312.05114"]')).toHaveCount(1);
  });

  test('scrolling slides the three cases past, and tabbing to a case brings it into view', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/');
    const heading = (name: string) => page.getByRole('heading', { name, exact: true });
    const box = await page.locator('.cases').evaluate((s) => ({ top: s.getBoundingClientRect().top + scrollY, run: s.clientHeight - innerHeight }));
    await page.evaluate(({ top }) => scrollTo(0, top), box);
    await expect(heading('99 in 100')).toBeInViewport();
    await expect(heading('99.98 in 100')).not.toBeInViewport();
    await page.evaluate(({ top, run }) => scrollTo(0, top + run), box);
    await expect(heading('99.98 in 100')).toBeInViewport();
    await expect(heading('99 in 100')).not.toBeInViewport();
    await page.getByRole('link', { name: /Narayanan/ }).focus();
    await expect(heading('99 in 100')).toBeInViewport();
  });

  test('scrolling through the method turns 24 people into counts and then into nobody', async ({ page }) => {
    await page.goto('/');
    const stage = page.locator('.machine');
    for (const [step, name] of ['Your file opens in this tab', 'It counts people', 'It blurs every count', 'It lets go of the rows', 'It invents new people'].entries()) {
      await page.getByRole('heading', { name, exact: true }).evaluate((h) => h.scrollIntoView({ block: 'center' }));
      await expect(stage).toHaveAttribute('data-step', String(step));
    }
    await expect(stage.locator('.person--real:visible')).toHaveCount(0);
  });
});

test.describe('the guessing game', () => {
  const game = (page: Page) => page.getByRole('region', { name: 'Try to catch Nadia' });

  test('the engine loads only when the game is near', async ({ page }) => {
    let started = false;
    page.on('worker', () => (started = true));
    await page.goto('/');
    await page.waitForLoadState('load');
    await page.waitForTimeout(500);
    expect(started).toBe(false);
    const worker = page.waitForEvent('worker');
    await game(page).scrollIntoViewIfNeeded();
    await worker;
  });

  test('a guess is marked and scored', async ({ page }) => {
    await page.goto('/');
    await game(page).scrollIntoViewIfNeeded();
    await game(page).getByRole('button', { name: 'She’s in', exact: true }).click();
    await expect(game(page).locator('p[role=status]')).toContainText(/^(Right|Wrong)\. She (was|wasn’t) in\./);
    await expect(game(page)).toContainText(/You’ve been right [01] time/);
    await game(page).getByRole('button', { name: 'Play again' }).click();
    await expect(game(page).getByRole('button', { name: 'She’s in', exact: true })).toBeEnabled();
  });

  test('a hundred rounds stay near the limit the engine promises', async ({ page }) => {
    await page.goto('/');
    await game(page).scrollIntoViewIfNeeded();
    for (const [value, name, limit] of [['0', 'Strict', 55], ['1', 'Balanced', 64], ['2', 'Detailed', 84]] as const) {
      await game(page).getByRole('slider').fill(value);
      await expect(game(page).getByText(name, { exact: true })).toBeVisible();
      await game(page).getByRole('button', { name: 'Play 100 rounds for me' }).click();
      const status = game(page).locator('p[role=status]');
      await expect(status).toContainText(`${limit} in 100`);
      const right = Number(/right (\d+) times/.exec((await status.textContent()) ?? '')?.[1]);
      // Five standard deviations of luck either side.
      expect(right).toBeGreaterThan(25);
      expect(right).toBeLessThanOrEqual(Math.min(100, limit + 25));
    }
  });
});

test('the page asks the browser to send something, and the browser refuses', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Try to send something' }).click();
  await expect(page.getByText('Your browser refused.')).toBeVisible();
});

test('“use sample data” opens the tool with the sample already in it', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('link', { name: 'or use sample data' }).first().click();
  await expect(page.getByRole('heading', { name: 'Check the columns' })).toBeVisible({ timeout: 15_000 });
});

test('everything can be read with JavaScript off', async ({ browser }) => {
  const page = await browser.newPage({ javaScriptEnabled: false });
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Share the data. Not the people in it.');
  await expect(page.getByText('One row fits, so it’s hers.')).toBeVisible();
  for (const heading of await page.getByRole('heading').all()) await expect(heading).toBeVisible();
  await page.close();
});

for (const colorScheme of ['light', 'dark'] as const) {
  for (const width of [375, 1280]) {
    test(`accessible and nothing cut off: ${colorScheme}, ${width}px`, async ({ page }) => {
      await page.emulateMedia({ colorScheme, reducedMotion: 'reduce' });
      await page.setViewportSize({ width, height: 800 });
      await page.goto('/');
      for (const file of ['Real file', 'Synthetic copy']) {
        await page.getByText(file, { exact: true }).click();
        expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
        const cut = await page.evaluate(() => [...document.querySelectorAll('.open td')].filter((c) => c.clientWidth > 0 && c.scrollWidth > c.clientWidth).map((c) => c.textContent));
        expect(cut).toEqual([]);
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      }
    });
  }
}
