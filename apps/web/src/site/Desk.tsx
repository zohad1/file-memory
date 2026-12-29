import { useEffect, useState, useSyncExternalStore } from 'react';
import { DemoComputer, type PowerCut } from '../lib/demo.ts';
import { BackendContext } from '../lib/useAsk.ts';
import { nameOf } from '../lib/words.ts';
import { Program } from '../program/Program.tsx';
import styles from './Desk.module.css';

const STEPS = [
  'writing the new copy',
  'making the drive really keep it',
  'giving it its name',
  'making the drive keep the name',
];

const DARK = 1100;

function Computer({ computer }: { computer: DemoComputer }) {
  const files = useSyncExternalStore(computer.subscribe, () => computer.files);
  const [chosen, setChosen] = useState(computer.letter);
  const [dark, setDark] = useState(false);
  const [said, setSaid] = useState('');
  const names = [...files.keys()].filter((path) => !path.includes('\\Lectures\\')).sort();
  const lectures = [...files.keys()].filter((path) => path.includes('\\Lectures\\'));
  // After the harmful program, the file has another name.
  const path = files.has(chosen) ? chosen : (names[0] ?? '');
  const harmed = names.some((one) => one.endsWith('.locked'));

  function tell({ step, before, after, read }: PowerCut) {
    setDark(false);
    setSaid(
      `The power is back. It went off at step ${step + 1} of 4, ${STEPS[step]}. Copies before: ${before}. Copies now: ${after}. All ${read} were read again, and all are good.`,
    );
  }

  function pull() {
    const cut = computer.pullThePlug(path);
    setSaid('');
    setDark(true);
    setTimeout(tell, DARK, cut);
  }

  return (
    <div className={styles.desk}>
      <section className={styles.computer} aria-labelledby="computer">
        <h3 id="computer">A pretended computer</h3>
        <p>Write something, delete it, or break it. Nothing here touches your real files.</p>
        <ul className={styles.files} aria-label="Files">
          {names.map((one) => (
            <li key={one}>
              <button type="button" aria-pressed={one === path} onClick={() => setChosen(one)}>
                {nameOf(one)}
              </button>
            </li>
          ))}
          <li>
            <span>Lectures \ {lectures.length} files</span>
          </li>
        </ul>
        <div className={styles.screen} data-dark={dark || undefined}>
          <textarea
            aria-label={path ? `Text of ${nameOf(path)}` : 'No file'}
            spellCheck={false}
            disabled={dark || path === ''}
            value={dark ? '' : (files.get(path) ?? '')}
            onChange={(event) => computer.write(path, event.target.value)}
          />
        </div>
        <div className={styles.actions}>
          <button
            type="button"
            className="button"
            disabled={dark || path === ''}
            onClick={() => {
              computer.delete(path);
              setSaid(`${nameOf(path)} is deleted. Find it on the right and put it back.`);
            }}
          >
            Delete this file
          </button>
          <button type="button" className="button" disabled={dark || path === ''} onClick={pull}>
            Pull the plug while it saves
          </button>
          <button
            type="button"
            className="button"
            disabled={dark || harmed || files.size < 40}
            onClick={() => {
              computer.harm();
              setSaid('All files are locked now, as ransomware does it. Look at the warning.');
            }}
          >
            Let ransomware in
          </button>
        </div>
        <p className={styles.said} role="status">
          {said}
        </p>
      </section>
      <section className={styles.window} aria-label="File Memory on this computer">
        <div data-dark={dark || undefined}>
          <Program />
        </div>
      </section>
    </div>
  );
}

export function Desk() {
  const [computer, setComputer] = useState<DemoComputer>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let current = true;
    DemoComputer.start().then(
      (started) => current && setComputer(started),
      () => current && setFailed(true),
    );
    return () => {
      current = false;
    };
  }, []);
  if (!computer) {
    return (
      <p className={styles.wait} role="status">
        {failed ? 'The demo could not be loaded. Please load the page again.' : 'Starting…'}
      </p>
    );
  }
  return (
    <BackendContext value={computer}>
      <Computer computer={computer} />
    </BackendContext>
  );
}
