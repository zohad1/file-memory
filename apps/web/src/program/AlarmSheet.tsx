import { useState } from 'react';
import type { Alarm } from '../lib/backend.ts';
import { useBackend } from '../lib/useAsk.ts';
import { clockOf, count, dayOf } from '../lib/words.ts';
import styles from './AlarmSheet.module.css';
import { restoreFolders } from './restore.ts';

interface Props {
  alarm: Alarm;
  folders: string[];
  look: (time: number) => void;
}

export function AlarmSheet({ alarm, folders, look }: Props) {
  const backend = useBackend();
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState('');
  const before = alarm.since - 1;

  async function bringBack() {
    setBusy(true);
    setDone(await restoreFolders(backend, folders, before));
    setBusy(false);
  }

  return (
    <section className={styles.sheet} aria-labelledby={`alarm-${alarm.id}`}>
      <h2 id={`alarm-${alarm.id}`}>{count(alarm.files, 'file')} changed or went within minutes</h2>
      <p>
        It began {dayOf(alarm.since).toLowerCase()} at {clockOf(alarm.since)}. If this was not you,
        a harmful program may be locking your files: switch off the internet and look for it first.
        All copies from before are still here.
      </p>
      {done && <p role="status">{done}</p>}
      <div className={styles.buttons}>
        <button type="button" className="button strong" disabled={busy} onClick={bringBack}>
          {busy ? 'Bringing them back…' : 'Bring all files back as they were'}
        </button>
        <button type="button" className="button" onClick={() => look(before)}>
          Look at the files from before
        </button>
        <button
          type="button"
          className="button"
          disabled={busy}
          onClick={() => backend.ask('calm', { alarm: alarm.id })}
        >
          {done ? 'Close this warning' : 'That was me'}
        </button>
      </div>
    </section>
  );
}
