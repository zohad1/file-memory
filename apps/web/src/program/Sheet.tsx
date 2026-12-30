import { useEffect, useState } from 'react';
import type { Cell, Changed, Line, Version } from '../lib/backend.ts';
import { useAsk, useBackend } from '../lib/useAsk.ts';
import { changeWords, whenOf } from '../lib/words.ts';
import styles from './Sheet.module.css';

const SIGNS = { same: ' ', old: '−', new: '+', skip: '' };
const SPOKEN = { same: '', old: 'Before: ', new: 'After: ', skip: '' };

function Lines({ lines }: { lines: Line[] }) {
  return (
    <ul className={styles.lines}>
      {lines.map((line, i) => (
        // Lines have no name of their own, and the list is never changed.
        <li key={i} data-is={line.is}>
          {line.is === 'skip' ? (
            <span className="hidden">Lines without a change are left out.</span>
          ) : (
            <>
              <span aria-hidden="true">{SIGNS[line.is]}</span>
              <p dir="auto">
                {SPOKEN[line.is] && <span className="hidden">{SPOKEN[line.is]}</span>}
                {line.parts.map((part, j) =>
                  part.hit ? <mark key={j}>{part.text}</mark> : part.text,
                )}
              </p>
            </>
          )}
        </li>
      ))}
    </ul>
  );
}

function Cells({ cells }: { cells: Cell[] }) {
  return (
    <div className={styles.cells}>
      <table>
        <thead>
          <tr>
            <th scope="col">Cell</th>
            <th scope="col">Before</th>
            <th scope="col">After</th>
          </tr>
        </thead>
        <tbody>
          {cells.map((cell) => (
            <tr key={`${cell.sheet} ${cell.at}`}>
              <th scope="row">
                {cell.sheet} {cell.at}
              </th>
              <td data-is="old">{cell.old ?? <span className="quiet">empty</span>}</td>
              <td data-is="new">{cell.new ?? <span className="quiet">empty</span>}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const KINDS: Record<string, string> = {
  svg: 'image/svg+xml',
  jpg: 'image/jpeg',
  ico: 'image/x-icon',
};

function Picture({ version, name }: { version: Version; name: string }) {
  const backend = useBackend();
  const [url, setUrl] = useState('');
  useEffect(() => {
    let made = '';
    let current = true;
    backend.bytes(version.path, version.id).then((bytes) => {
      if (!current) return;
      const end = version.path.split('.').pop()?.toLowerCase() ?? '';
      made = URL.createObjectURL(new Blob([bytes], { type: KINDS[end] ?? `image/${end}` }));
      setUrl(made);
    }, console.error);
    return () => {
      current = false;
      URL.revokeObjectURL(made);
    };
  }, [backend, version.id, version.path]);
  return (
    <figure>
      {url && <img src={url} alt={name} />}
      <figcaption>
        {name}, {whenOf(version.time)}
      </figcaption>
    </figure>
  );
}

const PICTURES = /\.(png|jpe?g|gif|webp|bmp|svg|ico|avif)$/i;

function Whole({ path, version }: { path: string; version: Version }) {
  const answer = useAsk<string | null>('text', { path, id: version.id });
  if (!answer) return null;
  if (answer.error) return <p role="alert">{answer.error}</p>;
  if (answer.value == null) {
    return <p className={styles.note}>This kind of file cannot be shown here. It is saved.</p>;
  }
  return (
    <pre className={styles.whole} dir="auto">
      {answer.value || '(empty)'}
    </pre>
  );
}

/** What is on one copy: what changed in it, or all of it. */
export function Sheet({ path, version }: { path: string; version: Version }) {
  const answer = useAsk<Changed>('change', { path, id: version.id });
  const [whole, setWhole] = useState(false);
  if (!answer) return <div className={styles.sheet} aria-busy="true" />;
  if (!answer.value) {
    return (
      <div className={styles.sheet}>
        <p role="alert">{answer.error}</p>
      </div>
    );
  }
  const { change, old } = answer.value;
  const picture = PICTURES.test(version.path);
  const first = change === null && version.size !== null;
  return (
    <div className={styles.sheet}>
      <div className={styles.head}>
        <p>
          <strong>{changeWords(change, version)}</strong>
          {old && change && change.kind !== 'same' && (
            <span className="quiet"> since the copy of {whenOf(old.time)}</span>
          )}
        </p>
        {version.size !== null && !picture && !first && (
          <button
            type="button"
            className="link"
            aria-pressed={whole}
            onClick={() => setWhole(!whole)}
          >
            {whole ? 'Show only what changed' : 'Show the whole text'}
          </button>
        )}
      </div>
      {picture && version.size !== null ? (
        <div className={styles.pictures}>
          {old?.size != null && <Picture version={old} name="Before" />}
          <Picture version={version} name={old?.size != null ? 'After' : 'The picture'} />
        </div>
      ) : (whole || first) && version.size !== null ? (
        <Whole path={path} version={version} />
      ) : (
        <>
          {change?.kind === 'text' && change.lines && <Lines lines={change.lines} />}
          {change?.kind === 'cells' && change.cells && <Cells cells={change.cells} />}
          {change?.kind === 'other' && (
            <p className={styles.note}>
              For this kind of file it can only say that it changed. Each copy is saved completely.
            </p>
          )}
        </>
      )}
    </div>
  );
}
