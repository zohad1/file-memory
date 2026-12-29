import type { Backend } from '../lib/backend.ts';
import { count } from '../lib/words.ts';

interface Done {
  done: number;
  failed: { path: string; why: string }[];
}

/** Brings folders back as they were at a time, and says how it went. */
export async function restoreFolders(
  backend: Backend,
  starts: string[],
  time: number,
  to?: string,
): Promise<string> {
  let done = 0;
  const failed: Done['failed'] = [];
  try {
    for (const folder of starts) {
      const start = folder.endsWith('\\') ? folder : `${folder}\\`;
      const one = await backend.ask<Done>('restore-folder', { start, time, to });
      done += one.done;
      failed.push(...one.failed);
    }
  } catch (error) {
    return `That did not work. ${(error as Error).message}`;
  }
  const first = failed[0];
  if (first) {
    return `${count(done, 'file is', 'files are')} back. ${count(failed.length, 'file')} could not be written, for example ${first.path}: ${first.why}`;
  }
  if (done === 0) return 'All files are already as they were then.';
  return `${count(done, 'file is', 'files are')} back. What was there before is saved, too.`;
}
