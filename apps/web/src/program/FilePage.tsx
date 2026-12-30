import { useState } from 'react';
import type { Version } from '../lib/backend.ts';
import { useAsk, useBackend } from '../lib/useAsk.ts';
import { count, dayOf, folderOf, nameOf, sizeOf, whenOf } from '../lib/words.ts';
import styles from './FilePage.module.css';
import { Sheet } from './Sheet.tsx';

/** White is the file as it is now, yellow the copy below it, and pink are all others. */
function paperOf(index: number): 'white' | 'yellow' | 'pink' {
  return index === 0 ? 'white' : index === 1 ? 'yellow' : 'pink';
}

function kindOf(version: Version, index: number): string {
  if (version.to) return `Moved to ${version.to}`;
  if (version.size === null) return 'Deleted';
  return index === 0 ? 'Now' : sizeOf(version.size);
}

interface Props {
  path: string;
  fresh: string;
  back: () => void;
}

export function FilePage({ path, fresh, back }: Props) {
  const backend = useBackend();
  const answer = useAsk<Version[]>('file', { path }, fresh);
  const [chosen, setChosen] = useState<number>();
  const [said, setSaid] = useState<{ text: string; bad?: boolean }>();
  const [busy, setBusy] = useState(false);
  if (!answer) return null;
  const versions = answer.value ?? [];
  const index = Math.max(
    0,
    versions.findIndex((one) => (chosen === undefined ? one.size !== null : one.id === chosen)),
  );
  const version = versions[index];
  const newest = versions[0];
  if (!version || !newest) {
    return (
      <>
        <button type="button" className="link" onClick={back}>
          Back
        </button>
        <p role="alert">{answer.error ?? 'There are no copies of this file any more.'}</p>
      </>
    );
  }
  const gone = newest.size === null;

  async function restore(beside: boolean) {
    if (!version) return;
    setBusy(true);
    try {
      const label = beside ? whenOf(version.time) : undefined;
      const ask = { path: version.path, id: version.id, to: path, beside: label };
      const to = await backend.ask<string>('restore', ask);
      setSaid({
        text: beside
          ? `Saved as ${nameOf(to)}, in the same folder.`
          : gone
            ? 'The file is back in its place.'
            : 'It is back. What was there before is saved, too, so you can undo this.',
      });
      setChosen(undefined);
    } catch (error) {
      setSaid({ text: (error as Error).message, bad: true });
    }
    setBusy(false);
  }

  const real = version.size !== null;
  return (
    <>
      <button type="button" className="link" onClick={back}>
        Back
      </button>
      <header className={styles.head}>
        <h2>{nameOf(path)}</h2>
        <p className="quiet">{folderOf(path)}</p>
        {gone && (
          <p className={styles.gone}>
            {newest.to
              ? `This file was moved to ${newest.to}.`
              : `This file was deleted ${whenOf(newest.time)}. Its copies are still here.`}
          </p>
        )}
      </header>
      <div className={styles.book}>
        <section className={styles.copies} aria-label="Copies of this file">
          <p>{count(versions.filter((one) => one.size !== null).length, 'copy', 'copies')}</p>
          <ol>
            {versions.map((one, i) => (
              <li key={one.id}>
                <button
                  type="button"
                  data-paper={paperOf(i)}
                  aria-pressed={i === index}
                  onClick={() => {
                    setChosen(one.id);
                    setSaid(undefined);
                  }}
                >
                  <span>{whenOf(one.time)}</span>
                  <small>{kindOf(one, i)}</small>
                </button>
              </li>
            ))}
          </ol>
        </section>
        <div className={styles.pad} data-paper={paperOf(index)}>
          <div className={styles.top}>
            <p>
              {dayOf(version.time)}, {whenOf(version.time).split(', ').pop()}
              {real && <span className="quiet"> · {sizeOf(version.size ?? 0)}</span>}
            </p>
            <div className={styles.buttons}>
              {real && (index > 0 || gone) && (
                <button
                  type="button"
                  className="button strong"
                  disabled={busy}
                  onClick={() => restore(false)}
                >
                  Put this copy back
                </button>
              )}
              {real && index > 0 && !gone && (
                <button
                  type="button"
                  className="button"
                  disabled={busy}
                  onClick={() => restore(true)}
                >
                  Save it beside the file
                </button>
              )}
              {backend.real && !gone && index === 0 && (
                <button
                  type="button"
                  className="button"
                  onClick={() =>
                    backend
                      .ask('show', { path })
                      .catch((error: Error) => setSaid({ text: error.message, bad: true }))
                  }
                >
                  Show it in its folder
                </button>
              )}
            </div>
          </div>
          {said && (
            <p className={styles.said} role={said.bad ? 'alert' : 'status'}>
              {said.text}
            </p>
          )}
          <Sheet key={version.id} path={path} version={version} />
        </div>
      </div>
    </>
  );
}
