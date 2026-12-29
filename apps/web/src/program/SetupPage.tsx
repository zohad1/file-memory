import { useEffect, useState } from 'react';
import type { About } from '../lib/backend.ts';
import { useAsk, useBackend } from '../lib/useAsk.ts';
import { sizeOf } from '../lib/words.ts';
import { FolderList } from './FolderList.tsx';
import styles from './SetupPage.module.css';

/** The first start: which folders, and where the copies go. */
export function SetupPage() {
  const backend = useBackend();
  const about = useAsk<About>('about', {})?.value;
  const [folders, setFolders] = useState<string[]>([]);
  const [place, setPlace] = useState('');
  const [starts, setStarts] = useState(true);
  const [trouble, setTrouble] = useState('');
  useEffect(() => {
    if (!about) return;
    setFolders(about.folders);
    setPlace(about.place);
  }, [about]);
  if (!about) return null;

  const drive = about.drives.find((one) => place.toUpperCase().startsWith(one.path.toUpperCase()));
  const alone = folders.some((one) => one.slice(0, 2).toUpperCase() === drive?.path.slice(0, 2));

  async function choosePlace() {
    const title = 'Where should the copies go?';
    const chosen = await backend.ask<string | null>('pick', { title });
    if (chosen) setPlace(chosen.endsWith('\\') ? `${chosen}File Memory` : `${chosen}\\File Memory`);
  }

  async function begin() {
    try {
      await backend.ask('start', { wanted: starts });
      await backend.ask('set', { folders, place });
    } catch (error) {
      setTrouble((error as Error).message);
    }
  }

  return (
    <div className={styles.setup}>
      <h2 className={styles.title}>Your files get a memory</h2>
      <p>From now on, each time a file in these folders changes, a copy of it is kept.</p>
      <section>
        <h3>Which folders should it keep?</h3>
        <FolderList folders={folders} change={setFolders} />
      </section>
      <section>
        <h3>Where should the copies go?</h3>
        <div className={styles.place}>
          <p>
            <strong>{place}</strong>
            {drive && <span className="quiet"> {sizeOf(drive.free)} free</span>}
          </p>
          <button type="button" className="button" onClick={choosePlace}>
            Choose another place
          </button>
        </div>
        {alone && (
          <p className="quiet">
            This is the same drive as some of your files. If the drive breaks, both are gone. You
            can add a USB stick as a second place in the settings.
          </p>
        )}
      </section>
      <label className={styles.starts}>
        <input
          type="checkbox"
          checked={starts}
          onChange={(event) => setStarts(event.target.checked)}
        />
        Start by itself with Windows, so that no change is missed
      </label>
      {trouble && <p role="alert">{trouble}</p>}
      <button
        type="button"
        className="button strong"
        disabled={folders.length === 0 || place === ''}
        onClick={begin}
      >
        Begin to remember
      </button>
    </div>
  );
}
