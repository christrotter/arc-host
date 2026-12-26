import { useEffect } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Segments, names } from '../controls.tsx';
import type { TabName } from '../store.ts';
import { stateOf } from './conditions.ts';

/** The window's pages: ⌘1 is the first. */
export const TABS: { value: TabName; title: string }[] = [
  { value: 'keyboard', title: 'Keyboard' },
  { value: 'keycodes', title: 'Keycodes' },
  { value: 'devices', title: 'Devices' },
  { value: 'logs', title: 'Logs' },
  { value: 'settings', title: 'Settings' },
];

/** The bar that the window is moved by. */
export function Top() {
  const state = useStore();
  const { status, board, service, tab, update } = state;
  const { shell, store } = useHere();
  const { words, kind } = stateOf(status?.boards.find(({ id }) => id === board?.id), state);
  useEffect(() => void shell.state(words, kind), [shell, words, kind]);
  return (
    <header className="top" data-tauri-drag-region>
      <span className="grow" data-tauri-drag-region>
        <span className="name" data-tauri-drag-region>Arc Host</span>
        <Button look="plain" className={names({ state: true, [kind]: kind })} title={`${words}. A click shows its page`} onClick={() => store.showDevice(null)}>
          {words}
        </Button>
        {service === 'gone' && (
          <Button isSmall onClick={() => shell.start().catch((why) => store.tell(String(why)))}>Start it</Button>
        )}
        {update.newer && <Button isSmall onClick={() => store.openTab('settings')}>Update to {update.newer.version}</Button>}
      </span>
      <Segments isTabs label="Pages" options={TABS} on={tab} onPick={store.openTab} />
      <span className="grow" data-tauri-drag-region />
    </header>
  );
}
