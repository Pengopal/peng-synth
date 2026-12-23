import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';
import data from '../../src/content/hero-data.json' with { type: 'json' };

const rows = (n: number | undefined) => (n ?? NaN).toLocaleString('en-US');

test('the search ends at one row in the real file, and at rows that belong to nobody in the copy', async ({ page }) => {
  await page.goto('/');
  const steps = page.getByRole('listitem').filter({ hasText: /She|Every row/ });
  await expect(steps).toContainText([0, 1, 3, 7].map((i) => rows(data.real.counts[i])));
  await expect(page.getByRole('row')).toHaveCount(2);
  await expect(page.getByRole('row').last()).toContainText('Depression');

  await page.getByRole('radio', { name: 'Real file' }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(steps).toContainText([0, 1, 3, 7].map((i) => rows(data.synthetic.counts[i])));
  await expect(page.getByRole('row')).toHaveCount(1 + (data.synthetic.counts[7] ?? 0));
  await expect(page.getByText('none is hers')).toBeVisible();
});

for (const width of [375, 1280]) {
  test(`the switch and table stay put when the file changes: ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await page.goto('/');
    const places = () => page.evaluate(() => ['.switch', '.file__rows'].map((s) => {
      const box = document.querySelector(s)!.getBoundingClientRect();
      return [box.top + scrollY, box.height];
    }));
    const before = await places();
    await page.getByText('Synthetic copy', { exact: true }).click();
    expect(await places()).toEqual(before);
  });
}

test('the opening works with JavaScript off', async ({ browser }) => {
  const page = await browser.newPage({ javaScriptEnabled: false });
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Share the data. Not the people in it.');
  await expect(page.getByText('One row fits, so it’s hers.')).toBeVisible();
  await page.getByText('Synthetic copy', { exact: true }).click();
  await expect(page.getByText('none is hers')).toBeVisible();
  await page.close();
});

for (const colorScheme of ['light', 'dark'] as const) {
  for (const width of [375, 1280]) {
    test(`accessible and nothing cut off: ${colorScheme}, ${width}px`, async ({ page }) => {
      await page.emulateMedia({ colorScheme });
      await page.setViewportSize({ width, height: 800 });
      await page.goto('/');
      for (const file of ['Real file', 'Synthetic copy']) {
        await page.getByText(file, { exact: true }).click();
        expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
        const cut = await page.evaluate(() => [...document.querySelectorAll('.fits td')].filter((c) => c.clientWidth > 0 && c.scrollWidth > c.clientWidth).map((c) => c.textContent));
        expect(cut).toEqual([]);
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      }
    });
  }
}
