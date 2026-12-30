import { useState } from 'react';
import { useBackend, useStatus } from '../lib/useAsk.ts';
import { AlarmSheet } from './AlarmSheet.tsx';
import { FilePage } from './FilePage.tsx';
import { FolderPage } from './FolderPage.tsx';
import styles from './Program.module.css';
import { RecentPage } from './RecentPage.tsx';
import { SettingsPage } from './SettingsPage.tsx';
import { SetupPage } from './SetupPage.tsx';
import { StatusLine } from './StatusLine.tsx';

export type View =
  | { at: 'recent' }
  | { at: 'file'; path: string; back: View }
  | { at: 'folder'; start: string; time: number | null }
  | { at: 'settings' };

const TABS = [
  ['recent', 'Changes'],
  ['folder', 'Folders'],
  ['settings', 'Settings'],
] as const;

/** Everything in the window. The website shows the same with a pretended computer. */
export function Program() {
  const { real } = useBackend();
  // On the website, it is a part of a page that has a main part already.
  const Page = real ? 'main' : 'div';
  const state = useStatus();
  const [view, setView] = useState<View>({ at: 'recent' });
  if (state === undefined) return null;
  if (state === null) {
    return (
      <div className={styles.program}>
        <p className={styles.gone} role="alert">
          The program does not answer. Please start File Memory again.
        </p>
      </div>
    );
  }
  // After each saved round, the lists are asked for again.
  const fresh = `${state.saved} ${state.versions} ${state.files}`;
  const set = state.folders.length > 0 && state.place !== null;
  const tab = view.at === 'file' ? view.back.at : view.at;
  return (
    <div className={styles.program}>
      <StatusLine state={state} />
      {set || view.at === 'settings' ? (
        <>
          <nav className={styles.tabs} aria-label="Parts of the program">
            {TABS.filter(([at]) => real || at !== 'settings').map(([at, name]) => (
              <button
                key={at}
                type="button"
                aria-current={tab === at ? 'page' : undefined}
                onClick={() => setView(at === 'folder' ? { at, start: '', time: null } : { at })}
              >
                {name}
              </button>
            ))}
          </nav>
          <Page className={styles.page}>
            {state.alarms.map((alarm) => (
              <AlarmSheet
                key={alarm.id}
                alarm={alarm}
                folders={state.folders}
                look={(time) => setView({ at: 'folder', start: '', time })}
              />
            ))}
            {view.at === 'recent' && (
              <RecentPage
                fresh={fresh}
                files={state.files}
                open={(path) => setView({ at: 'file', path, back: view })}
              />
            )}
            {view.at === 'file' && (
              <FilePage
                key={view.path}
                path={view.path}
                fresh={fresh}
                back={() => setView(view.back)}
              />
            )}
            {view.at === 'folder' && (
              <FolderPage
                start={view.start}
                time={view.time}
                fresh={fresh}
                folders={state.folders}
                go={(start, time) => setView({ at: 'folder', start, time })}
                open={(path) => setView({ at: 'file', path, back: view })}
              />
            )}
            {view.at === 'settings' && <SettingsPage state={state} />}
          </Page>
        </>
      ) : (
        <Page className={styles.page}>
          <SetupPage />
        </Page>
      )}
    </div>
  );
}
