import { useBackend } from '../lib/useAsk.ts';
import styles from './FolderList.module.css';

interface Props {
  folders: string[];
  change: (folders: string[]) => void;
}

export function FolderList({ folders, change }: Props) {
  const backend = useBackend();

  async function add() {
    const title = 'Which folder should be kept, too?';
    const chosen = await backend.ask<string | null>('pick', { title });
    if (!chosen) return;
    const inside = (one: string, other: string) =>
      `${one}\\`.toLowerCase().startsWith(`${other}\\`.replace('\\\\', '\\').toLowerCase());
    if (folders.some((one) => inside(chosen, one))) return;
    // Folders in the new one are kept with it.
    change([...folders.filter((one) => !inside(one, chosen)), chosen]);
  }

  return (
    <>
      <ul className={styles.list}>
        {folders.map((folder) => (
          <li key={folder}>
            <span>{folder}</span>
            <button
              type="button"
              className="link"
              aria-label={`Leave out ${folder}`}
              onClick={() => change(folders.filter((one) => one !== folder))}
            >
              Leave out
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className="button" onClick={add}>
        Add a folder
      </button>
    </>
  );
}
