import { readFileSync } from 'node:fs';
import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';
import data from '../../src/content/method-data.json' with { type: 'json' };

const pages = ['/', '/app', '/method'];
const site = 'https://synth.pengopal.com';

test('every link inside the site goes somewhere, down to the section', async ({ page, request }) => {
  for (const from of [...pages, '/nowhere']) {
    await page.goto(from);
    const links = await page.locator('a[href]').evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).href));
    for (const link of new Set(links.filter((l) => new URL(l).origin === new URL(page.url()).origin))) {
      const { pathname, hash } = new URL(link);
      const response = await request.get(pathname);
      expect(response.status(), `${from} links to ${link}`).toBe(pathname === '/nowhere' ? 404 : 200);
      // The tool reads #sample itself.
      if (hash && hash !== '#sample') expect(await response.text(), `${from} links to ${link}`).toContain(`id="${hash.slice(1)}"`);
    }
  }
});

test('every page has its own title and description, and is in the sitemap', async ({ page, request }) => {
  const seen = { title: new Set<string>(), description: new Set<string | null>() };
  for (const path of pages) {
    await page.goto(path);
    seen.title.add(await page.title());
    seen.description.add(await page.locator('meta[name=description]').getAttribute('content'));
    await expect(page.locator('link[rel=canonical]')).toHaveAttribute('href', site + path);
    // Links and the sitemap use the address itself, not one that redirects to it.
    expect((await request.get(path, { maxRedirects: 0 })).status()).toBe(200);
  }
  expect(seen.title.size).toBe(pages.length);
  expect(seen.description.size).toBe(pages.length);

  expect(await (await request.get('/robots.txt')).text()).toContain(`Sitemap: ${site}/sitemap.xml`);
  const listed = [...(await (await request.get('/sitemap.xml')).text()).matchAll(/<loc>(.*?)<\/loc>/g)].map((m) => m[1]);
  expect(listed.sort()).toEqual(pages.map((p) => site + p).sort());
});

test('an address that doesn’t exist says so and offers a way on', async ({ page }) => {
  const response = await page.goto('/nowhere');
  expect(response?.status()).toBe(404);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('No page matches that address');
  await expect(page.locator('meta[name=robots]')).toHaveAttribute('content', 'noindex');
  await page.getByRole('link', { name: 'Go to the home page' }).click();
  await expect(page).toHaveURL('/');
});

test('a file that’s missing for a moment isn’t remembered as missing for long', async ({ page, request }) => {
  await page.goto('/');
  const script = await page.locator('link[rel=stylesheet]').first().getAttribute('href');
  // The rule for these files covers missing ones too, so a browser would keep the "not found" for just as long.
  for (const [path, status] of [[script!, 200], ['/_astro/missing.js', 404]] as const) {
    const response = await request.get(path);
    expect(response.status()).toBe(status);
    const rule = response.headers()['cache-control']!;
    expect(rule).not.toContain('immutable');
    expect(Number(/max-age=(\d+)/.exec(rule)?.[1])).toBeLessThanOrEqual(3600);
  }
});

test('private project files are not on the site', async ({ request }) => {
  for (const path of ['/.env', '/.git/config', '/_headers', '/wrangler.jsonc', '/package.json', '/src/pages/app.astro', '/_astro/']) {
    expect((await request.get(path)).status(), path).toBe(404);
  }
});

test('the 404 picture isn’t cut off', async ({ page }) => {
  await page.goto('/nowhere');
  const inside = await page.locator('main svg').evaluate((svg: SVGSVGElement) => {
    const { x, y, width, height } = svg.getBBox();
    const box = svg.viewBox.baseVal;
    return x >= 0 && y >= 0 && x + width <= box.width && y + height <= box.height;
  });
  expect(inside).toBe(true);
});

test.describe('the method page', () => {
  test('the menu marks the section that was picked, even when the page can’t scroll that far', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 1200 });
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/method');
    const menu = page.getByRole('navigation', { name: 'On this page' });
    for (const link of await menu.getByRole('link').all()) {
      await link.click();
      await expect(link).toHaveAttribute('aria-current', 'location');
      await expect(menu.locator('[aria-current]')).toHaveCount(1);
    }
    // Scrolling away moves the mark on.
    await page.evaluate(() => scrollTo(0, 0));
    await expect(menu.getByRole('link', { name: 'References' })).not.toHaveAttribute('aria-current');
  });

  test('gives the same numbers as the engine', async ({ page }) => {
    await page.goto('/method');
    const promise = page.getByRole('table', { name: 'What each privacy level promises' });
    for (const [i, name] of ['Strict', 'Balanced', 'Detailed'].entries()) {
      const level = data.levels[i]!;
      const row = promise.getByRole('row').filter({ has: page.getByRole('rowheader', { name }) });
      await expect(row).toContainText(String(level.epsilon));
      // Rounded up, so that it never promises more than is true.
      await expect(row).toContainText(`${Math.ceil(level.worstCaseGuess * 100)} in 100`);
    }
    const steps = page.getByRole('region', { name: 'Where the privacy budget goes' }).getByRole('listitem');
    await expect(steps).toHaveCount(7);
    const { ranges, columns, choosing, pairs } = data.shares;
    for (const [step, share] of [[1, ranges], [2, columns], [3, choosing], [4, pairs]] as const) {
      await expect(steps.nth(step)).toContainText(`${Math.round(share * 100)}%`);
    }
    await expect(page.getByRole('main')).toContainText(`ε = ${data.twice.epsilon.toFixed(2)}`);
  });

  test('shows the benchmark exactly as it was measured', async ({ page }) => {
    await page.goto('/method');
    const measured = readFileSync(new URL('../../../docs/benchmark.md', import.meta.url), 'utf8');
    const table = page.getByRole('table', { name: 'Results on the Adult census file' });
    for (const name of ['Real data', 'Strict', 'Balanced', 'Detailed']) {
      const f1 = new RegExp(`^\\| ${name} \\|[^|]*\\| ([\\d.]+) `, 'm').exec(measured)?.[1];
      expect(f1).toBeTruthy();
      await expect(table.getByRole('row').filter({ has: page.getByRole('rowheader', { name }) })).toContainText(f1!);
    }
  });

  test('never claims to be the best', async ({ page }) => {
    for (const path of pages) {
      await page.goto(path);
      expect(await page.locator('body').innerText()).not.toMatch(/most accurate|state.of.the.art|best (method|tool|quality|generator)/i);
    }
  });
});

for (const path of ['/method', '/nowhere']) {
  for (const colorScheme of ['light', 'dark'] as const) {
    for (const width of [320, 375, 1280]) {
      test(`${path} is accessible and fits: ${colorScheme}, ${width}px`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await page.setViewportSize({ width, height: 800 });
        await page.goto(path);
        expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      });
    }
  }
}
