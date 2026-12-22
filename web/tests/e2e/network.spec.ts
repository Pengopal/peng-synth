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
  await expect(page.getByText('Engine 0.1.0')).toBeVisible();
  expect(downloads.filter((u) => u.includes('.wasm'))).toEqual([]);
});

test('the worker cannot send anything either', async ({ page }) => {
  const [worker] = await Promise.all([page.waitForEvent('worker'), page.goto('/app')]);
  const outcome = await worker.evaluate(() => fetch('/robots.txt').then(() => 'sent', () => 'blocked'));
  expect(outcome).toBe('blocked');
});
