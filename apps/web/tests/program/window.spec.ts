import { type ChildProcess, spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import AxeBuilder from '@axe-core/playwright';
import { type Browser, chromium, expect, type Page, test } from '@playwright/test';

const EXE = fileURLToPath(new URL('../../../../target/release/file-memory.exe', import.meta.url));
const FILES = fileURLToPath(new URL('../../../../crates/memory/tests/files/', import.meta.url));
const PORT = 9333;

let home = '';
let mine = '';
let program: ChildProcess | undefined;
let browser: Browser | undefined;

function start(...args: string[]): ChildProcess {
  const env = {
    ...process.env,
    // The window is a page in WebView2, so it can be tested as one.
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
  };
  return spawn(EXE, ['--home', home, ...args], { env, stdio: 'ignore' });
}

async function openWindow(): Promise<Page> {
  // The first window on a new computer may take half a minute. The browser answers before it has a
  // page.
  const end = Date.now() + 60_000;
  while (Date.now() < end) {
    browser ??= await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => undefined);
    const pages = browser?.contexts().flatMap((context) => context.pages()) ?? [];
    if (pages[0]) return pages[0];
    await sleep(200);
  }
  throw new Error(browser ? 'The window has no page.' : 'There is no window.');
}

/** The browser holds its files for a while after its end. What is left is for Windows to tidy. */
async function tidy(folder: string): Promise<void> {
  for (let i = 0; i < 20; i++) {
    try {
      return rmSync(folder, { recursive: true, force: true });
    } catch {
      await sleep(500);
    }
  }
}

test.beforeEach(() => {
  home = mkdtempSync(join(tmpdir(), 'file-memory-window-'));
  mine = join(home, 'mine');
  mkdirSync(mine);
  const settings = { folders: [mine], place: join(home, 'memory') };
  writeFileSync(join(home, 'settings.json'), JSON.stringify(settings));
});

test.afterEach(async () => {
  await browser?.close();
  browser = undefined;
  // With its browser, which would hold the folder for some more seconds.
  if (program?.pid) spawnSync('taskkill', ['/pid', String(program.pid), '/T', '/F']);
  await tidy(home);
});

test('shows what changed in a Word letter and brings the old one back', async () => {
  const letter = join(mine, 'Letter to the school.docx');
  const first = readFileSync(join(FILES, 'letter-1.docx'));
  writeFileSync(letter, first);
  program = start();
  const page = await openWindow();
  const row = page.getByRole('button', { name: /Letter to the school/ });
  await expect(row).toContainText('New file');

  writeFileSync(letter, readFileSync(join(FILES, 'letter-2.docx')));
  await expect(page.getByText('1 paragraph changed, 1 added')).toBeVisible();
  await row.first().click();
  await expect(page.locator('mark')).toHaveText(['Thursday.', 'Friday.']);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);

  await page.getByRole('button', { name: /13 kB/ }).click();
  await expect(page.getByText('Dear Ms Khan,')).toBeVisible();
  await page.getByRole('button', { name: 'Put this copy back' }).click();
  await expect(page.getByText('It is back.')).toBeVisible();
  expect(readFileSync(letter).equals(first)).toBe(true);
  await expect(page.getByText('3 copies', { exact: true })).toBeVisible();
});

test('shows a folder as it was and brings deleted files back', async () => {
  mkdirSync(join(mine, 'photos'));
  for (let i = 0; i < 12; i++) writeFileSync(join(mine, 'photos', `${i}.jpg`), `photo ${i}`);
  program = start();
  const page = await openWindow();
  await expect(page.getByText('12 copies of 12 files')).toBeVisible();
  await sleep(1500);
  rmSync(join(mine, 'photos'), { recursive: true });
  await expect(page.getByText('12 copies of 0 files')).toBeHidden();
  await expect(page.getByText('Deleted').first()).toBeVisible();
  await page
    .getByRole('button', { name: /\b3\.jpg/ })
    .first()
    .click();
  await page.getByRole('button', { name: 'Put this copy back' }).click();
  await expect(page.getByText('The file is back in its place.')).toBeVisible();
  expect(readFileSync(join(mine, 'photos', '3.jpg'), 'utf8')).toBe('photo 3');
});

test('is set up in one step, and a second start only shows the window', async () => {
  rmSync(join(home, 'settings.json'));
  program = start();
  const page = await openWindow();
  await expect(page.getByRole('heading', { name: 'Your files get a memory' })).toBeVisible();
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
  // Not with the real folders of whoever runs this test.
  await page.evaluate(
    ([folder, place]) =>
      fetch('/api/set', { method: 'POST', body: JSON.stringify({ folders: [folder], place }) }),
    [mine, join(home, 'memory')],
  );
  writeFileSync(join(mine, 'a.txt'), 'first');
  await expect(page.getByText('1 copy of 1 file')).toBeVisible();
  const second = start();
  const code = await new Promise((done) => second.on('exit', done));
  expect(code).toBe(0);
  expect(program.exitCode).toBeNull();
  expect(existsSync(join(home, 'memory'))).toBe(true);
});
