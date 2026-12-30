import { useState } from 'react';
import type { Entry } from '../lib/backend.ts';
import { useAsk, useBackend } from '../lib/useAsk.ts';
import { count, dayOf, fieldOf, nameOf, sizeOf, whenOf } from '../lib/words.ts';
import styles from './FolderPage.module.css';
import { restoreFolders } from './restore.ts';

const HOUR = 3_600_000;
const TIMES = [
  ['Now', null],
  ['An hour ago', HOUR],
  ['A day ago', 24 * HOUR],
  ['A week ago', 7 * 24 * HOUR],
] as const;

interface Props {
  /** The folder, with a sign at its end. Empty for the list of chosen folders. */
  start: string;
  /** `null` for how it is now. */
  time: number | null;
  fresh: string;
  folders: string[];
  go: (start: string, time: number | null) => void;
  open: (path: string) => void;
}

/** The chosen folder that this one is in, and the folders between them. */
function wayTo(start: string, folders: string[]): { name: string; start: string }[] {
  const root = folders.map((one) => (one.endsWith('\\') ? one : `${one}\\`));
  const top = root.find((one) => start.startsWith(one));
  if (!top) return [];
  const way = [{ name: nameOf(top.slice(0, -1)) || top, start: top }];
  let at = top;
  for (const part of start.slice(top.length).split('\\').filter(Boolean)) {
    at += `${part}\\`;
    way.push({ name: part, start: at });
  }
  return way;
}

function Files({ start, time, fresh, go, open }: Omit<Props, 'folders'>) {
  const answer = useAsk<Entry[]>('folder', { start, time }, fresh);
  if (!answer) return null;
  if (answer.error) return <p role="alert">{answer.error}</p>;
  const list = answer.value ?? [];
  if (list.length === 0) return <p className="quiet">There were no files here at this time.</p>;
  return (
    <ul className={styles.list}>
      {list.map(({ name, files, bytes, version }) => (
        <li key={name}>
          <button
            type="button"
            data-folder={version === null || undefined}
            onClick={() => (version ? open(version.path) : go(`${start}${name}\\`, time))}
          >
            <span className={styles.name}>{name}</span>
            <span className="quiet">
              {version
                ? `${sizeOf(bytes)}, ${whenOf(version.time)}`
                : `${count(files, 'file')}, ${sizeOf(bytes)}`}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

/** Folders as they were at any time. */
export function FolderPage({ start, time, fresh, folders, go, open }: Props) {
  const backend = useBackend();
  const [asked, setAsked] = useState(false);
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState('');
  const way = wayTo(start, folders);
  const here = start === '' ? folders : [start];

  function move(next: string, when: number | null) {
    setAsked(false);
    setSaid('');
    go(next, when);
  }

  async function bringBack(elsewhere: boolean) {
    if (time === null) return;
    let to: string | null = null;
    if (elsewhere) {
      to = await backend.ask<string | null>('pick', { title: 'Where should the files go?' });
      if (to === null) return;
    }
    setBusy(true);
    setSaid(await restoreFolders(backend, here, time, to ?? undefined));
    setBusy(false);
    setAsked(false);
  }

  return (
    <>
      <fieldset className={styles.when}>
        <legend>Show my folders as they were</legend>
        {TIMES.map(([name, ago]) => (
          <button
            key={name}
            type="button"
            className="button"
            aria-pressed={ago === null ? time === null : undefined}
            onClick={() => move(start, ago === null ? null : Date.now() - ago)}
          >
            {name}
          </button>
        ))}
        <label>
          <span>on</span>
          <input
            type="datetime-local"
            aria-label="Day and time"
            max={fieldOf(Date.now())}
            value={fieldOf(time ?? Date.now())}
            onChange={(event) => {
              const chosen = event.target.valueAsNumber;
              if (Number.isNaN(chosen)) return;
              // The end of this minute, so that a copy of this minute is in it.
              const local = new Date(event.target.value).getTime() + 59_999;
              move(start, Math.min(local, Date.now()));
            }}
          />
        </label>
      </fieldset>

      <nav className={styles.way} aria-label="Where you are">
        <button type="button" className="link" onClick={() => move('', time)}>
          All folders
        </button>
        {way.map((one) => (
          <button
            key={one.start}
            type="button"
            className="link"
            aria-current={one.start === start ? 'location' : undefined}
            onClick={() => move(one.start, time)}
          >
            {one.name}
          </button>
        ))}
      </nav>

      <div className={styles.sheet} data-old={time !== null || undefined}>
        <div className={styles.head}>
          <h2>{time === null ? 'Now' : `${dayOf(time)}, ${whenOf(time).split(', ').pop()}`}</h2>
          {time !== null && !asked && (
            <button type="button" className="button strong" onClick={() => setAsked(true)}>
              Bring this back
            </button>
          )}
        </div>
        {asked && time !== null && (
          <div className={styles.ask}>
            <p>
              Every file {start === '' ? 'in your folders' : `in ${way.at(-1)?.name}`} becomes as it
              was then, and deleted files come back. What is there now is saved first, and files
              that came later stay.
            </p>
            <div>
              <button
                type="button"
                className="button strong"
                disabled={busy}
                onClick={() => bringBack(false)}
              >
                {busy ? 'Bringing them back…' : 'Yes, in their old place'}
              </button>
              {backend.real && (
                <button
                  type="button"
                  className="button"
                  disabled={busy}
                  onClick={() => bringBack(true)}
                >
                  Into another folder
                </button>
              )}
              <button
                type="button"
                className="button"
                disabled={busy}
                onClick={() => setAsked(false)}
              >
                No
              </button>
            </div>
          </div>
        )}
        {said && (
          <p className={styles.said} role="status">
            {said}
          </p>
        )}
        {start === '' ? (
          <ul className={styles.list}>
            {folders.map((folder) => (
              <li key={folder}>
                <button
                  type="button"
                  data-folder
                  onClick={() => move(folder.endsWith('\\') ? folder : `${folder}\\`, time)}
                >
                  <span className={styles.name}>{nameOf(folder) || folder}</span>
                  <span className="quiet">{folder}</span>
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <Files start={start} time={time} fresh={fresh} go={move} open={open} />
        )}
      </div>
    </>
  );
}
