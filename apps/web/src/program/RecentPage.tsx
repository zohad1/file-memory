import { useDeferredValue, useEffect, useRef, useState } from 'react';
import type { Changed, Version } from '../lib/backend.ts';
import { useAsk, useBackend } from '../lib/useAsk.ts';
import { changeWords, clockOf, dayOf, folderOf, nameOf } from '../lib/words.ts';
import styles from './RecentPage.module.css';

/** What changed in this version. It is only asked for when the row can be seen. */
function Summary({ version }: { version: Version }) {
  const backend = useBackend();
  const place = useRef<HTMLSpanElement>(null);
  const known = version.from || version.size === null ? changeWords(null, version) : '';
  const [text, setText] = useState(known);
  useEffect(() => {
    if (known || !place.current) return;
    const watcher = new IntersectionObserver(([row]) => {
      if (!row?.isIntersecting) return;
      watcher.disconnect();
      backend
        .ask<Changed>('change', { path: version.path, id: version.id, short: true })
        .then(({ change }) => setText(changeWords(change, version)))
        .catch(() => setText('Changed'));
    });
    watcher.observe(place.current);
    return () => watcher.disconnect();
  }, [backend, known, version]);
  return (
    <span ref={place} className={styles.what} data-gone={version.size === null || undefined}>
      {text || '…'}
    </span>
  );
}

interface Props {
  fresh: string;
  files: number;
  open: (path: string) => void;
}

export function RecentPage({ fresh, files, open }: Props) {
  const [typed, setTyped] = useState('');
  const text = useDeferredValue(typed.trim());
  const [before, setBefore] = useState<number[]>([]);
  const finding = text !== '';
  const answer = useAsk<Version[]>(
    finding ? 'find' : 'recent',
    finding ? { text } : { before: before.at(-1) },
    fresh,
  );
  const list = answer?.value ?? [];
  const days = Map.groupBy(list, (version) => dayOf(version.time));
  const oldest = list.at(-1);

  return (
    <>
      <div className={styles.search}>
        <label htmlFor="find">Find a file</label>
        <input
          id="find"
          type="search"
          autoComplete="off"
          spellCheck={false}
          placeholder="A part of its name"
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
        />
      </div>
      {answer?.error && <p role="alert">{answer.error}</p>}
      {answer?.value && list.length === 0 && (
        <p className={styles.empty}>
          {finding
            ? `No file has “${text}” in its name or folder.`
            : files === 0
              ? 'There are no copies yet. They come as soon as there are files in your folders.'
              : 'There is nothing older.'}
        </p>
      )}
      {[...days].map(([day, versions]) => (
        <section key={day} className={styles.day} aria-labelledby={`day-${versions[0]?.id}`}>
          <h2 id={`day-${versions[0]?.id}`}>{day}</h2>
          <ul>
            {versions.map((version) => (
              <li key={version.id}>
                <button type="button" onClick={() => open(version.path)}>
                  <time>{clockOf(version.time)}</time>
                  <span className={styles.name}>{nameOf(version.path)}</span>
                  <Summary version={version} />
                  <span className={styles.folder}>{folderOf(version.path)}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
      {!finding && (
        <div className={styles.more}>
          {before.length > 0 && (
            <button type="button" className="button" onClick={() => setBefore(before.slice(0, -1))}>
              Newer changes
            </button>
          )}
          {oldest && list.length === 60 && (
            <button
              type="button"
              className="button"
              onClick={() => setBefore([...before, oldest.id])}
            >
              Older changes
            </button>
          )}
        </div>
      )}
    </>
  );
}
