import type { Change, Version } from './backend.ts';

const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });
const date = new Intl.DateTimeFormat('en-GB', { weekday: 'long', day: 'numeric', month: 'long' });
const short = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short' });

const DAY = 86_400_000;

function midnight(time: number): number {
  return new Date(time).setHours(0, 0, 0, 0);
}

export function clockOf(time: number): string {
  return clock.format(time);
}

/** The day, as people say it. */
export function dayOf(time: number, now = Date.now()): string {
  // Days with a change of the clock have 23 or 25 hours.
  const days = Math.round((midnight(now) - midnight(time)) / DAY);
  if (days === 0) return 'Today';
  if (days === 1) return 'Yesterday';
  const year = new Date(time).getFullYear();
  return date.format(time) + (year === new Date(now).getFullYear() ? '' : ` ${year}`);
}

export function whenOf(time: number, now = Date.now()): string {
  const days = Math.round((midnight(now) - midnight(time)) / DAY);
  if (days === 0) return clockOf(time);
  if (days === 1) return `yesterday, ${clockOf(time)}`;
  return `${short.format(time)}, ${clockOf(time)}`;
}

/** The value of a field for a date and a time. */
export function fieldOf(time: number): string {
  const local = new Date(time - new Date(time).getTimezoneOffset() * 60_000);
  return local.toISOString().slice(0, 16);
}

export function sizeOf(bytes: number): string {
  if (bytes < 1000) return `${bytes} bytes`;
  const units = ['kB', 'MB', 'GB', 'TB'];
  let size = bytes / 1000;
  let unit = 0;
  while (size >= 999.5 && unit < units.length - 1) {
    size /= 1000;
    unit += 1;
  }
  return `${size < 10 ? size.toFixed(1) : Math.round(size)} ${units[unit]}`;
}

export function count(number: number, one: string, many = `${one}s`): string {
  return `${number.toLocaleString('en')} ${number === 1 ? one : many}`;
}

export function nameOf(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export function folderOf(path: string): string {
  return path.slice(0, Math.max(0, path.length - nameOf(path).length - 1));
}

/** What changed, in a few words. */
export function changeWords(change: Change | null, version: Version): string {
  if (version.from) {
    const same = folderOf(version.from) === folderOf(version.path);
    return same ? `New name, was ${nameOf(version.from)}` : `Moved from ${folderOf(version.from)}`;
  }
  if (version.size === null) return 'Deleted';
  if (!change) return 'New file';
  if (change.kind === 'same') return 'Saved again without a change';
  if (change.kind === 'picture') return 'Picture changed';
  if (change.kind === 'other') return 'Changed';
  const unit = change.kind === 'cells' ? 'cell' : change.unit;
  const parts = [
    [change.changed, 'changed'],
    [change.added, 'added'],
    [change.removed, 'removed'],
  ] as const;
  const words = parts.filter(([number]) => number > 0);
  if (words.length === 0) return 'Only its form changed, not the text';
  return words
    .map(([number, what], i) => (i === 0 ? `${count(number, unit)} ${what}` : `${number} ${what}`))
    .join(', ');
}
