import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

/** The pretended computer, and the program beside it. */
async function open(page: Page) {
  await page.goto('/');
  const program = page.getByRole('region', { name: 'File Memory on this computer' });
  await expect(program.getByText('Everything is saved.')).toBeVisible();
  return { program, text: page.getByRole('textbox', { name: /^Text of/ }) };
}

test('keeps what was typed and says what changed', async ({ page }) => {
  const { program, text } = await open(page);
  await text.fill((await text.inputValue()).replace('Friday', 'Saturday'));
  // What changed is only asked for when the row can be seen.
  await program.getByRole('list').first().scrollIntoViewIfNeeded();
  await expect(program.getByText('1 line changed').first()).toBeVisible();
  await program
    .getByRole('button', { name: /Letter to the school/ })
    .first()
    .click();
  await expect(program.locator('mark')).toHaveText(['Friday.', 'Saturday.']);
  await expect(program.getByText('3 copies', { exact: true })).toBeVisible();
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
});

test('brings back a story that somebody deleted', async ({ page }) => {
  const { program, text } = await open(page);
  await page.getByRole('button', { name: 'Story.txt', exact: true }).click();
  await expect(text).toHaveValue('The fisherman\n');
  await program
    .getByRole('button', { name: /Story\.txt/ })
    .first()
    .click();
  await expect(program.getByText('He had one net and no luck.')).toBeVisible();
  await program.getByRole('list').getByRole('button').nth(1).click();
  await program.getByRole('button', { name: 'Put this copy back' }).click();
  await expect(program.getByText('It is back.')).toBeVisible();
  await expect(text).toHaveValue(/He had one net and no luck/);
});

test('loses nothing when the plug is pulled, again and again', async ({ page }) => {
  const { text } = await open(page);
  for (let i = 0; i < 4; i++) {
    await text.fill(`Attempt ${i}`);
    await page.getByRole('button', { name: 'Pull the plug while it saves' }).click();
    const said = page.getByRole('status').filter({ hasText: 'The power is back.' });
    await expect(said).toBeVisible();
    const [, before, after, read] =
      /before: (\d+)\. Copies now: (\d+)\. All (\d+)/.exec(await said.innerText()) ?? [];
    expect(Number(after)).toBeGreaterThanOrEqual(Number(before));
    expect(read).toBe(after);
    await expect(text).toHaveValue(`Attempt ${i}`);
  }
});

test('undoes what ransomware did', async ({ page }) => {
  const { program, text } = await open(page);
  const letter = await text.inputValue();
  await page.getByRole('button', { name: 'Let ransomware in' }).click();
  await expect(program.getByRole('heading', { name: /47 files changed/ })).toBeVisible();
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
  await program.getByRole('button', { name: 'Bring all files back as they were' }).click();
  await expect(program.getByText('47 files are back.')).toBeVisible();
  await page.getByRole('button', { name: 'Letter to the school.txt', exact: true }).click();
  await expect(text).toHaveValue(letter);
  await program.getByRole('button', { name: 'Close this warning' }).click();
  await expect(program.getByRole('heading', { name: /47 files changed/ })).toBeHidden();
});

test('shows a folder as it was a week ago', async ({ page }) => {
  const { program } = await open(page);
  await program.getByRole('button', { name: 'Folders' }).click();
  await program.getByRole('button', { name: 'A week ago' }).click();
  await program.getByRole('button', { name: /^Documents/ }).click();
  await expect(program.getByRole('button', { name: /^Lectures/ })).toContainText('44 files');
  await expect(program.getByRole('button', { name: /^Costs/ })).toBeVisible();
  // The letter was written later.
  await expect(program.getByRole('button', { name: /^Letter/ })).toBeHidden();
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
});

test('fits the screen and offers the program', async ({ page }) => {
  await open(page);
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(wide).toBeLessThanOrEqual(0);
  const link = page.getByRole('link', { name: 'Download for Windows' }).first();
  await expect(link).toHaveAttribute('href', /releases\/latest\/download\/file-memory\.exe$/);
});
