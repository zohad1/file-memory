import { useEffect, useState } from 'react';
import type { State } from '../lib/backend.ts';
import { useBackend } from '../lib/useAsk.ts';
import { count, nameOf, whenOf } from '../lib/words.ts';
import styles from './StatusLine.module.css';

function ago(time: number, now: number): string {
  const minutes = Math.floor((now - time) / 60_000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${count(minutes, 'minute')} ago`;
  return whenOf(time, now);
}

function words(state: State, now: number): { tone: 'good' | 'busy' | 'bad'; text: string } {
  if (state.trouble) return { tone: 'bad', text: `Nothing is saved. ${state.trouble}` };
  if (!state.place || state.folders.length === 0) return { tone: 'busy', text: 'Not set up yet' };
  if (state.damaged.length > 0) {
    const what = count(state.damaged.length, 'part');
    return { tone: 'bad', text: `${what} of the memory cannot be read. See Settings.` };
  }
  if (state.saving) {
    const left = state.left > 0 ? `, ${state.left.toLocaleString('en')} to go` : '';
    return { tone: 'busy', text: `Saving ${nameOf(state.saving)}${left}` };
  }
  if (!state.looked) return { tone: 'busy', text: 'Looking at your files' };
  const waiting = state.problems.length;
  if (waiting > 0) {
    return {
      tone: 'busy',
      text: `Everything is saved but ${count(waiting, 'file')}. See Settings.`,
    };
  }
  const last = state.saved ? `Last copy ${ago(state.saved, now)}.` : '';
  return { tone: 'good', text: `Everything is saved. ${last}` };
}

/** One line that is always there, because a backup that stops silently is worse than none. */
export function StatusLine({ state }: { state: State }) {
  const { real } = useBackend();
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 10_000);
    return () => clearInterval(timer);
  }, []);
  const { tone, text } = words(state, Math.max(now, state.saved ?? 0));
  return (
    <header className={styles.line} data-tone={tone}>
      {real && <h1 className="hidden">File Memory</h1>}
      <span className={styles.sheets} aria-hidden="true">
        <i />
        <i />
        <i />
      </span>
      <p role="status">{text}</p>
      {state.files > 0 && (
        <p className={styles.count}>
          {count(state.versions, 'copy', 'copies')} of {count(state.files, 'file')}
        </p>
      )}
    </header>
  );
}
