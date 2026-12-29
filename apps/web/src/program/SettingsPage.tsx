import { useState } from 'react';
import type { About, Settings, State } from '../lib/backend.ts';
import { useAsk, useBackend } from '../lib/useAsk.ts';
import { count, sizeOf, whenOf } from '../lib/words.ts';
import { FolderList } from './FolderList.tsx';
import styles from './SettingsPage.module.css';

function Second({ state, change }: { state: State; change: (place: string | null) => void }) {
  const backend = useBackend();
  const { second } = state;
  async function choose() {
    const title = 'Where is the second place? For example a USB stick';
    const chosen = await backend.ask<string | null>('pick', { title });
    if (chosen) change(chosen.endsWith('\\') ? `${chosen}File Memory` : `${chosen}\\File Memory`);
  }
  return (
    <section>
      <h2>A second place</h2>
      <p>
        If this drive breaks, everything on it is gone. With a second place, such as a USB stick,
        all copies are there, too. It may be away: when it comes back, it catches up.
      </p>
      {second && (
        <p>
          <strong>{second.place}</strong>
          <br />
          {second.trouble ??
            (second.time
              ? `Equal since ${whenOf(second.time)}.${second.there ? '' : ' Not there at the moment.'}`
              : second.there
                ? 'Copying soon.'
                : 'Not there at the moment.')}
        </p>
      )}
      <div className={styles.buttons}>
        <button type="button" className="button" onClick={choose}>
          {second ? 'Choose another one' : 'Choose a second place'}
        </button>
        {second && (
          <button type="button" className="button" onClick={() => change(null)}>
            No second place
          </button>
        )}
      </div>
    </section>
  );
}

const MOST = 20;

export function SettingsPage({ state }: { state: State }) {
  const backend = useBackend();
  const [turn, setTurn] = useState(0);
  const settings = useAsk<Settings>('settings', {}, turn)?.value;
  const about = useAsk<About>('about', {}, turn)?.value;
  const [trouble, setTrouble] = useState('');
  if (!settings || !about) return null;

  async function change(name: string, ask: Record<string, unknown>) {
    try {
      await backend.ask(name, ask);
      setTrouble('');
    } catch (error) {
      setTrouble((error as Error).message);
    }
    setTurn((old) => old + 1);
  }

  return (
    <div className={styles.settings}>
      {trouble && (
        <p className={styles.trouble} role="alert">
          {trouble}
        </p>
      )}
      {state.damaged.length > 0 && (
        <section>
          <h2>Parts of the memory that cannot be read</h2>
          <p>
            The drive may be old or broken. If the second place is there, these parts come back from
            it. All other copies are still good.
          </p>
          <ul className={styles.names}>
            {state.damaged.map((name) => (
              <li key={name}>{name}</li>
            ))}
          </ul>
        </section>
      )}
      {state.problems.length > 0 && (
        <section>
          <h2>Files that could not be read yet</h2>
          <p>They are tried again every half a minute.</p>
          <ul className={styles.names}>
            {state.problems.slice(0, MOST).map(({ path, why }) => (
              <li key={path}>
                {path}
                <br />
                <span className="quiet">{why}</span>
              </li>
            ))}
          </ul>
          {state.problems.length > MOST && <p>And {state.problems.length - MOST} more.</p>}
        </section>
      )}
      <section>
        <h2>Folders that are kept</h2>
        <FolderList folders={settings.folders} change={(folders) => change('set', { folders })} />
        <p className="quiet">
          Copies of a folder that you leave out stay in the memory until their time is over. Folders
          named {settings.skip.join(', ')} and files over {sizeOf(settings.largest)} are not kept.
        </p>
      </section>
      <section>
        <h2>The memory</h2>
        <p>
          <strong>{settings.place}</strong>
          <br />
          {count(state.versions, 'copy', 'copies')}, {sizeOf(state.bytes)} together.{' '}
          {state.checked
            ? `All of it was read and found good ${whenOf(state.checked)}.`
            : 'It is read again, bit by bit, to find a drive that goes bad.'}
        </p>
        <p className="quiet">
          Every copy is kept for {settings.rule.all} days. After that one for each hour until day{' '}
          {settings.rule.hourly}, and then one for each day. The last copy always stays, and deleted
          files stay for {settings.rule.gone} days.
        </p>
      </section>
      <Second state={state} change={(second) => change('set', { second })} />
      <section>
        <h2>With Windows</h2>
        <label className={styles.starts}>
          <input
            type="checkbox"
            checked={about.starts}
            onChange={(event) => change('start', { wanted: event.target.checked })}
          />
          Start by itself with Windows
        </label>
      </section>
      <p className="quiet">File Memory {about.version}</p>
    </div>
  );
}
