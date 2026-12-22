import { expect, test } from '@playwright/test';

for (const path of ['/', '/app']) {
  test(`${path} cannot send anything anywhere`, async ({ page }) => {
    const elsewhere: string[] = [];
    page.on('request', (r) => {
      if (/^https?:/.test(r.url()) && !r.url().startsWith('http://127.0.0.1:4329')) elsewhere.push(r.url());
    });
    await page.goto(path);
    const outcome = await page.evaluate(() => fetch('/robots.txt').then(() => 'sent', () => 'blocked'));
    expect(outcome).toBe('blocked');
    expect(elsewhere).toEqual([]);
  });
}

test('the engine runs without a separate download', async ({ page }) => {
  const downloads: string[] = [];
  page.on('request', (r) => downloads.push(r.url()));
  await page.goto('/app');
  await page.getByRole('button', { name: 'Use sample data' }).click();
  await expect(page.getByRole('heading', { name: 'Check the columns' })).toBeVisible();
  expect(downloads.filter((u) => u.includes('.wasm'))).toEqual([]);
});

test('the worker cannot send anything either', async ({ page }) => {
  await page.goto('/app');
  const [worker] = await Promise.all([page.waitForEvent('worker'), page.getByRole('button', { name: 'Use sample data' }).click()]);
  const outcome = await worker.evaluate(() => fetch('/robots.txt').then(() => 'sent', () => 'blocked'));
  expect(outcome).toBe('blocked');
});
