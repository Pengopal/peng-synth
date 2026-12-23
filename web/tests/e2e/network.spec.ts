import { expect, test, type Page } from '@playwright/test';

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
  // The engine starts as soon as the page opens.
  const [worker] = await Promise.all([page.waitForEvent('worker'), page.goto('/app')]);
  const outcome = await worker.evaluate(() => fetch('/robots.txt').then(() => 'sent', () => 'blocked'));
  expect(outcome).toBe('blocked');
});

test('the tool tells Cloudflare not to add scripts of its own', async ({ request }) => {
  expect((await request.get('/app')).headers()['cache-control']).toBe('public, max-age=0, must-revalidate, no-transform');
});

/** Loads Cloudflare's visit counter and reports a visit, the way Cloudflare does on the live site. */
async function countVisit(page: Page, path: string) {
  await page.route('https://static.cloudflareinsights.com/**', (r) => r.fulfill({ contentType: 'text/javascript', body: 'window.counter = true;' }));
  await page.route('https://synth.pengopal.com/**', (r) => r.fulfill({ headers: { 'access-control-allow-origin': '*' }, body: '' }));
  await page.goto(path);
  return page.evaluate(async () => {
    const script = document.createElement('script');
    script.src = 'https://static.cloudflareinsights.com/beacon.min.js/v1';
    const loaded = await new Promise((done) => {
      script.onload = () => done(true);
      script.onerror = () => done(false);
      document.head.append(script);
    });
    const send = (url: string) => fetch(url, { method: 'POST' }).then(() => true, () => false);
    return { loaded, reported: await send('https://synth.pengopal.com/cdn-cgi/rum'), elsewhere: await send('https://synth.pengopal.com/other') };
  });
}

for (const path of ['/', '/method']) {
  test(`${path} can count visits, and send nothing else`, async ({ page }) => {
    expect(await countVisit(page, path)).toEqual({ loaded: true, reported: true, elsewhere: false });
  });
}

test('the tool cannot even count visits', async ({ page }) => {
  expect(await countVisit(page, '/app')).toEqual({ loaded: false, reported: false, elsewhere: false });
});
