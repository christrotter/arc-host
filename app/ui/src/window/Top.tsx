import { useEffect } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Segments, names } from '../controls.tsx';
import { type State, type TabName, hasSeveral, keyOf } from '../store.ts';
import { stateOf, useOf } from './conditions.ts';
import { withDue } from './days.ts';

/** The window's pages: ⌘1 is the first. */
const TABS: { value: TabName; title: string }[] = [
  { value: 'keyboard', title: 'Keyboard' },
  { value: 'devices', title: 'Devices' },
  { value: 'trackball', title: 'Trackball' },
  { value: 'insights', title: 'Insights' },
  { value: 'logs', title: 'Logs' },
  { value: 'settings', title: 'Settings' },
];

/** One more for whoever has the firmware's folder. */
export const tabsOf = ({ status }: State) =>
  status?.settings.firmware ? [...TABS, { value: 'developer' as const, title: 'Developer' }] : TABS;

/** The bar that the window is moved by. */
export function Top() {
  const state = useStore();
  const { status, board, service, tab, update } = state;
  const { shell, store } = useHere();
  const shown = status?.boards.find(({ id }) => id === board?.id);
  const well = stateOf(shown, state);
  const now = withDue(well, shown);
  const { kind } = now;
  // nobody should change one keyboard and think that it's the other
  const words = board && hasSeveral(state) ? `${keyOf(board).slice(0, 8)}, ${useOf(board, state).toLowerCase()}: ${now.words}` : now.words;
  // the menu bar's icon is about the one that the user types on
  const inUse = status?.boards.find((one) => one.product === 'keyboard' && one.isActive);
  const trayIs = inUse ? stateOf(inUse, state) : well;
  // the icon itself is for how the keyboard is
  const tray = { words: withDue(trayIs, inUse).words, kind: trayIs.kind };
  useEffect(() => void shell.state(tray.words, tray.kind), [shell, tray.words, tray.kind]);
  return (
    <header className="top" data-tauri-drag-region>
      <span className="how" data-tauri-drag-region>
        <span className="name" data-tauri-drag-region>Arc Host</span>
        <Button look="plain" className={names({ state: true, [kind]: kind })} title={`${words}. Click to see details`} onClick={() => (now === well ? store.showDevice(null) : store.openTab('trackball'))}>
          {words}
        </Button>
        {service === 'gone' && (
          <Button isSmall onClick={() => shell.start().catch((why) => store.tell(String(why)))}>Start host service</Button>
        )}
        {update.newer && <Button isSmall onClick={() => store.openTab('settings')}>Update to {update.newer.version}</Button>}
      </span>
      <Segments isTabs label="Pages" options={tabsOf(state)} on={tab} onPick={store.openTab} />
      <span className="grow" data-tauri-drag-region />
    </header>
  );
}
