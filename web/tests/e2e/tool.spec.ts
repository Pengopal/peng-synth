import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Download, type Page } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { file, people } from './files';

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const step = (page: Page, heading: string) => expect(page.getByRole('heading', { level: 1, name: heading })).toBeVisible();
const text = async (d: Download) => readFile(await d.path(), 'utf8');

async function add(page: Page, f: ReturnType<typeof file>) {
  await page.locator('input[type=file]').setInputFiles(f);
}
async function download(page: Page, name: string) {
  const [d] = await Promise.all([page.waitForEvent('download'), button(page, name).click()]);
  return d;
}
async function generate(page: Page) {
  await button(page, 'Generate').click();
  await step(page, 'Your synthetic file is ready');
}
/** An exact row count keeps the size of the real file from appearing by luck. */
async function exactly(page: Page, rows: string) {
  await page.getByText('An exact number').click();
  await page.getByLabel('Number of rows').fill(rows);
}

test.beforeEach(({ page }) => page.goto('/app'));

test('the sample gives a finished file in four clicks, offline, with no requests', async ({ page, context }) => {
  await expect(button(page, 'Use sample data')).toBeVisible();
  // A picture can still be in memory, which would hide a later screen asking for it again.
  await context.route('**/brand/**', (route) => route.abort());
  await page.reload();
  // The page loads the engine at once, so it can be unplugged before a file is ever added.
  await page.waitForLoadState('networkidle');
  await context.setOffline(true);
  const requests: string[] = [];
  page.on('request', (r) => /^https?:/.test(r.url()) && requests.push(r.url()));

  await button(page, 'Use sample data').click();
  await step(page, 'Check the columns');
  await button(page, 'Choose privacy').click();
  await generate(page);
  const csv = await download(page, 'Download CSV');

  expect(csv.suggestedFilename()).toBe('clinic_visits-synthetic.csv');
  const lines = (await text(csv)).trim().split('\n');
  expect(lines[0]?.trim()).toBe('patient_name,area,birth_year,sex,visit_date,department,diagnosis,cost');
  expect(lines.length).toBeGreaterThan(19_000);

  // The first screen comes back whole, picture included.
  await button(page, 'Start with another file').click();
  await expect.poll(() => page.locator('.spreadsheet').evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0);
  expect(requests).toEqual([]);
});

test('the data sheet states the guarantee and never the real size', async ({ page }) => {
  await add(page, people(1729));
  await button(page, 'Choose privacy').click();
  await exactly(page, '900');
  await generate(page);
  const sheet = await download(page, 'Download data sheet');
  expect(sheet.suggestedFilename()).toBe('people-data-sheet.html');
  const html = await text(sheet);
  for (const part of ['ε = 3', 'δ = 0.000001', 'PrivSyn', 'Category', 'Number']) expect(html).toContain(part);
  expect(html).not.toMatch(/1,?729/);
  expect(html).not.toContain('Zyxomma');
});

test('the results never show the real size or a one-of-a-kind value', async ({ page }) => {
  await add(page, people(1729));
  await button(page, 'Choose privacy').click();
  await exactly(page, '900');
  await generate(page);
  const html = await page.content();
  expect(html).not.toMatch(/1,?729/);
  expect(html).not.toContain('Zyxomma');
  expect(await text(await download(page, 'Download CSV'))).not.toContain('Zyxomma');
});

test('says where the file is on every step', async ({ page }) => {
  const promise = page.getByText('Your file is in this tab only.');
  await expect(promise).toBeInViewport();
  await button(page, 'Use sample data').click();
  await step(page, 'Check the columns');
  await expect(promise).toBeInViewport();
  await button(page, 'Choose privacy').click();
  await step(page, 'Choose a privacy level');
  await expect(promise).toBeInViewport();
  await generate(page);
  await expect(promise).toBeInViewport();
});

test('an exact number of rows is exact', async ({ page }) => {
  await button(page, 'Use sample data').click();
  await button(page, 'Choose privacy').click();
  await exactly(page, '100,000');
  await generate(page);
  expect((await text(await download(page, 'Download CSV'))).trim().split('\n')).toHaveLength(100_001);
});

test('a number of rows that makes no sense is refused before starting', async ({ page }) => {
  await button(page, 'Use sample data').click();
  await button(page, 'Choose privacy').click();
  await exactly(page, '600000');
  await button(page, 'Generate').click();
  await expect(page.getByText('Enter a number from 1 to 500,000.')).toBeVisible();
  await expect(page.getByLabel('Number of rows')).toBeFocused();
});

test('versions of the same file add up, even after opening it again', async ({ page }) => {
  await button(page, 'Use sample data').click();
  await button(page, 'Choose privacy').click();
  await generate(page);
  await button(page, 'Start with another file').click();
  await button(page, 'Use sample data').click();
  await button(page, 'Choose privacy').click();
  await expect(page.getByText(/already made 1 version/)).toBeVisible();
  await expect(page.getByText(/only that one counts/)).toHaveCount(0);
  await generate(page);
  await expect(page.getByText(/ε 4\.33/)).toBeVisible();
});

test('a file dropped during a run replaces it', async ({ page }) => {
  await button(page, 'Use sample data').click();
  await button(page, 'Choose privacy').click();
  await exactly(page, '500000');
  await button(page, 'Generate').click();
  await expect(button(page, 'Stop')).toBeVisible();
  await page.evaluate(() => {
    const data = new DataTransfer();
    data.items.add(new File(['colour,size\n' + 'red,1\nblue,2\n'.repeat(700)], 'paint.csv', { type: 'text/csv' }));
    window.dispatchEvent(new DragEvent('drop', { dataTransfer: data, cancelable: true }));
  });
  await step(page, 'Check the columns');
  await expect(page.getByRole('heading', { level: 2, name: 'colour' })).toBeVisible();
  await expect(page.getByText('patient_name')).toHaveCount(0);
  await button(page, 'Choose privacy').click();
  await expect(page.getByText(/already made/)).toHaveCount(0);
});

test('stopping leaves everything ready to run again, and costs no privacy', async ({ page }) => {
  await button(page, 'Use sample data').click();
  await button(page, 'Choose privacy').click();
  await exactly(page, '500000');
  await button(page, 'Generate').click();
  await button(page, 'Stop').click();
  await expect(button(page, 'Generate')).toBeEnabled();
  await expect(page.getByText(/already made/)).toHaveCount(0);
  await page.getByLabel('Number of rows').fill('50');
  await generate(page);
});

test('a crash is explained, and a new file still works', async ({ page }) => {
  await button(page, 'Use sample data').click();
  await step(page, 'Check the columns');
  await page.workers()[0]?.evaluate(() => void setTimeout(() => { throw new Error('out of memory'); }));
  await button(page, 'Choose privacy').click();
  await button(page, 'Generate').click();
  await expect(page.getByRole('alert')).toContainText('The engine stopped');
  await add(page, people(1200));
  await step(page, 'Check the columns');
});

test('a small file comes with a warning before anything runs', async ({ page }) => {
  await add(page, people(500));
  await button(page, 'Choose privacy').click();
  await expect(page.getByText(/fewer than 1,000 rows/)).toBeVisible();
  await expect(button(page, 'Generate')).toBeVisible();
});

for (const [what, content, says] of [
  ['malformed', 'a,b\n1,2\n3,4,5\n', /line 3/],
  ['not text', Buffer.from([0x50, 0x4b, 3, 4, 0xff, 0xfe, 0, 0x81]), /CSV text file/],
  ['empty', '', /This file is empty/],
  ['missing a closing quote', 'a,b\n1,x\n2,"y\n3,z\n', /quote mark at line 3 never closes/],
] as const) {
  test(`a file that is ${what} is explained, and another can be added`, async ({ page }) => {
    await add(page, file('bad.csv', content as string));
    await expect(page.getByRole('alert')).toContainText(says);
    await add(page, people(1200));
    await step(page, 'Check the columns');
  });
}

test('columns can be changed, and leaving them all out is refused', async ({ page }) => {
  await add(page, people(1200));
  await page.getByLabel('What age holds').selectOption('Leave out');
  await button(page, 'Set public values').nth(1).click();
  await expect(page.getByLabel('Public values, one on each line')).toHaveValue('Leeds\nYork');
  await button(page, 'Make these public').click();
  await expect(page.getByText('2 values are public.')).toBeVisible();
  await page.getByLabel('What job holds').selectOption('Leave out');
  await page.getByLabel('What town holds').selectOption('Leave out');
  await button(page, 'Choose privacy').click();
  await expect(page.getByRole('alert')).toContainText('Keep at least one column.');
  await page.getByLabel('What town holds').selectOption('Category');
  await button(page, 'Choose privacy').click();
  await generate(page);
  expect((await text(await download(page, 'Download CSV'))).split(/\r?\n/)[0]).toBe('town');
});

test('stopping, and adding another file, work offline too', async ({ page, context }) => {
  await page.waitForLoadState('networkidle');
  await context.setOffline(true);
  await button(page, 'Use sample data').click();
  await button(page, 'Choose privacy').click();
  await exactly(page, '500000');
  await button(page, 'Generate').click();
  await button(page, 'Stop').click();
  await page.getByLabel('Number of rows').fill('50');
  await generate(page);
  await button(page, 'Start with another file').click();
  await add(page, people(1200));
  await step(page, 'Check the columns');
});

test('an engine that can’t load says so, and doesn’t blame the file', async ({ page, context }) => {
  await context.route(/engine\.worker/, (route) => route.abort());
  await page.reload();
  await add(page, people(1200));
  await expect(page.getByRole('alert')).toContainText('couldn’t load');
});

test('nothing becomes public until the person says so, and rare values are pointed out', async ({ page }) => {
  await add(page, people(1200));
  await button(page, 'Set public values').first().click();
  await expect(page.getByText(/Only a few rows have .*Zyxomma Unique/)).toBeVisible();
  // Filled in but not confirmed, so the engine must still hide the one person who has this value.
  await button(page, 'Choose privacy').click();
  await generate(page);
  expect(await text(await download(page, 'Download CSV'))).not.toContain('Zyxomma');

  await page.getByRole('button', { name: /Columns/ }).click();
  await button(page, 'Set public values').first().click();
  const list = page.getByLabel('Public values, one on each line');
  await list.fill('baker\njudge\nnurse');
  await expect(page.getByText(/Only a few rows have/)).toHaveCount(0);
  await button(page, 'Make these public').click();
  await expect(page.getByText('3 values are public.')).toBeVisible();
  await button(page, 'Hide rare values again').click();
  await expect(button(page, 'Set public values').first()).toBeVisible();
});

test('a file with no column names doesn’t publish its first person', async ({ page }) => {
  const rows = Array.from({ length: 1500 }, (_, i) => `${1950 + (i % 50)},${'FM'[i % 2]},${['Flu', 'Asthma'][i % 2]}`);
  await add(page, file('visits.csv', ['1987,F,HIV', ...rows].join('\n')));
  await expect(page.getByText('Is the first row somebody’s data?')).toBeVisible();
  await button(page, 'Choose privacy').click();
  await step(page, 'Check the columns');
  await expect(page.getByRole('alert')).toContainText('Is the first row somebody’s data?');
  await button(page, 'Yes, it’s data').click();
  await expect(page.getByRole('heading', { level: 2, name: 'column_1' })).toBeVisible();
  await expect(page.getByText(/We read 1,501 rows/)).toBeVisible();
  await button(page, 'Choose privacy').click();
  await generate(page);
  const csv = await text(await download(page, 'Download CSV'));
  expect(csv.split(/\r?\n/)[0]).toBe('column_1,column_2,column_3');
  expect(csv).not.toContain('HIV');
});

test('column names that only look like data can be kept', async ({ page }) => {
  await add(page, file('sales.csv', 'shop,2023,2024\n' + 'Leeds,10,12\nYork,11,15\nHull,9,8\n'.repeat(500)));
  await button(page, 'No, they’re column names').click();
  await button(page, 'Choose privacy').click();
  await step(page, 'Choose a privacy level');
  await page.getByRole('button', { name: /Columns/ }).click();
  await expect(page.getByRole('heading', { level: 2, name: '2023' })).toBeVisible();
  await expect(page.getByText('Is the first row somebody’s data?')).toHaveCount(0);
});

test('rows with no ID are left out, and the page says how many', async ({ page }) => {
  const rows = Array.from({ length: 1500 }, (_, i) => `${i % 3 ? `p${i % 400}` : ''},${['nurse', 'judge'][i % 2]}`);
  await add(page, file('visits.csv', ['patient_id,job', ...rows].join('\n')));
  await expect(page.getByText(/500 rows have no patient_id/)).toBeVisible();
  await page.getByText('No', { exact: true }).click();
  await expect(page.getByText(/rows have no patient_id/)).toHaveCount(0);
});

test('amounts with symbols are explained instead of quietly lost', async ({ page }) => {
  const rows = Array.from({ length: 1200 }, (_, i) => `"$${40 + (i % 50)},${100 + (i % 800)}",${20 + (i % 40)}`);
  await add(page, file('pay.csv', ['salary,age', ...rows].join('\n')));
  await expect(page.getByText(/These look like numbers/)).toHaveCount(1);
  await expect(page.getByLabel('What salary holds')).toHaveValue('category');
});

test('works with the keyboard alone, and each step starts at its heading', async ({ page }) => {
  await button(page, 'Use sample data').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1, name: 'Check the columns' })).toBeFocused();
  await button(page, 'Choose privacy').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1, name: 'Choose a privacy level' })).toBeFocused();
  await page.getByRole('radio', { name: /Balanced/ }).focus();
  await page.keyboard.press('ArrowUp');
  await expect(page.getByRole('radio', { name: /Strict/ })).toBeChecked();
});

test('nothing is kept in the browser', async ({ page }) => {
  await button(page, 'Use sample data').click();
  await button(page, 'Choose privacy').click();
  await generate(page);
  const kept = await page.evaluate(async () => [localStorage.length, sessionStorage.length, (await indexedDB.databases()).length, document.cookie]);
  expect(kept).toEqual([0, 0, 0, '']);
});

for (const colorScheme of ['light', 'dark'] as const) {
  for (const width of [375, 1280]) {
    test(`accessible and never too wide: ${colorScheme}, ${width}px`, async ({ page }) => {
      await page.emulateMedia({ colorScheme });
      await page.setViewportSize({ width, height: 800 });
      const check = async () => {
        const { violations } = await new AxeBuilder({ page }).analyze();
        expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(' | ')}`)).toEqual([]);
        expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
        // A clipped control doesn't widen the page, so look at each one too.
        for (const control of await page.locator('main :is(button, select, textarea, input:not([type=file]))').all()) {
          const box = await control.boundingBox();
          expect(box && box.x >= 0 && box.x + box.width <= width, await control.evaluate((e) => e.outerHTML)).toBe(true);
        }
      };
      await expect(button(page, 'Use sample data')).toBeVisible();
      await check();
      await button(page, 'Use sample data').click();
      await step(page, 'Check the columns');
      await page.getByText('Yes', { exact: true }).click();
      await button(page, 'Set a public range').first().click();
      await button(page, 'Set public values').first().click();
      await check();
      await button(page, 'Choose privacy').click();
      await expect(page.getByText(/Keeps groups/).first()).toBeVisible();
      await check();
      await generate(page);
      await check();
    });
  }
}

test('a column too small to describe safely is left empty, and the page says so', async ({ page }) => {
  await add(page, people(60));
  await button(page, 'Choose privacy').click();
  await page.getByText('Strict', { exact: true }).click();
  await generate(page);
  await expect(page.getByText(/^age is empty\./)).toBeVisible();
  const ages = (await text(await download(page, 'Download CSV'))).trim().split(/\r?\n/).slice(1).map((l) => l.split(',')[2]);
  expect(ages.every((a) => a === '')).toBe(true);
});
