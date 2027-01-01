import { useEffect } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Segments, names } from '../controls.tsx';
import { type State, type TabName, boardsOf, keyOf, titleOf } from '../store.ts';
import { type Condition, keyboardIs, serviceIs, stateOf, wledOf } from './conditions.ts';
import { dueWords, withDue } from './days.ts';
import { Search } from './Search.tsx';

/** The window's pages: ⌘1 is the first. */
const TABS: { value: TabName; title: string }[] = [
  { value: 'keyboard', title: 'Keyboard' },
  { value: 'devices', title: 'Devices' },
  { value: 'trackball', title: 'Trackball' },
  { value: 'metrics', title: 'Metrics' },
  { value: 'settings', title: 'Settings' },
];

/** One more for whoever has the firmware's folder. */
export const tabsOf = ({ status }: State) =>
  status?.settings.firmware ? [...TABS, { value: 'developer' as const, title: 'Developer' }] : TABS;

interface Thing extends Condition {
  id: string;
  title: string;
  icon: keyof typeof ICONS;
}

/** Whatever the user has, each with how it is. */
function thingsOf(state: State): Thing[] {
  const { service, status } = state;
  const boards: Thing[] = boardsOf(state).map((board) => ({
    id: keyOf(board), title: titleOf(board, state), icon: board.product,
    ...stateOf(status?.boards.includes(board) ? board : undefined, state),
  }));
  const wled: Thing[] = service === 'here' && status?.wled.address ? [{ id: 'wled', title: 'WLED', icon: 'wled', ...wledOf(state) }] : [];
  return [...boards, ...wled];
}

/** The bar that the window is moved by. */
export function Top() {
  const state = useStore();
  const { status, board, tab, update } = state;
  const { shell, store } = useHere();
  const shown = status?.boards.find(({ id }) => id === board?.id);
  const now = keyboardIs(shown, state);
  const things = thingsOf(state);
  const all = things.map(({ title, words }) => `${title}: ${words}`).join('\n');
  const due = shown?.trackballsDue ?? [];
  const service = serviceIs(state);
  // the menu bar's icon is about the one that the user types on
  const inUse = status?.boards.find((one) => one.product === 'keyboard' && one.isActive);
  const trayIs = inUse ? stateOf(inUse, state) : now;
  // the icon itself is for how the keyboard is
  const tray = { words: withDue(trayIs, inUse).words, kind: trayIs.kind };
  useEffect(() => void shell.state(tray.words, tray.kind), [shell, tray.words, tray.kind]);
  return (
    <header className="top" data-tauri-drag-region>
      <span className="how" data-tauri-drag-region>
        <span className="name" data-tauri-drag-region>Arc Host</span>
        <span className="things-here" role="group" aria-label="Devices">
          {things.map(({ id, title, icon, words, kind }) => (
            <button
              key={id} type="button" className={names({ thing: true, [kind]: kind })} aria-label={`${title}: ${words}`}
              title={`${all}\nClick to see details`} onClick={() => store.showDevice(id)}
            >
              <Icon name={icon} />
            </button>
          ))}
          {due.length > 0 && (
            <button type="button" className="thing warn" aria-label={dueWords(due)} title={dueWords(due)} onClick={() => store.openTabOf('trackball', 'Overview')}>
              <Icon name="cleaning" />
            </button>
          )}
        </span>
        {now.kind !== 'ready' && state.service === 'here' && (
          <Button look="plain" className={names({ state: true, [now.kind]: now.kind })} title={`${now.words}. Click to see details`} onClick={() => store.showDevice(null)}>
            {now.words}
          </Button>
        )}
        {update.newer && <Button isSmall title={update.newer.version} onClick={() => store.openTabOf('settings', 'General')}>Update to latest version</Button>}
      </span>
      <Segments isTabs label="Pages" options={tabsOf(state)} on={tab} onPick={store.openTab} />
      <span className="grow" data-tauri-drag-region />
      <Search />
      <Button
        look="plain" className={names({ state: true, service: true, [service.kind]: service.kind })} title={`Host service: ${service.words}`}
        aria-label={`Host service: ${service.words}`} onClick={() => store.openTabOf('settings', 'General')}
      >
        {service.words}
      </Button>
    </header>
  );
}

/** Each in a box of 20 by 20. */
const ICONS = {
  keyboard: <><rect x="1.5" y="5" width="17" height="10" rx="2" /><path d="M5 8.5h.01M8.3 8.5h.01M11.7 8.5h.01M15 8.5h.01M6 11.8h8" /></>,
  pedals: <><rect x="2.5" y="3.5" width="6" height="11" rx="1.5" /><rect x="11.5" y="3.5" width="6" height="11" rx="1.5" /><path d="M2 17h16" /></>,
  wled: <><path d="M7.5 15h5M8.3 17.5h3.4" /><path d="M10 2.5a5 5 0 0 0-3 9c.6.5 1 1.2 1 2h4c0-.8.4-1.5 1-2a5 5 0 0 0-3-9Z" /></>,
  cleaning: <><circle cx="9" cy="11" r="5.8" /><path d="M6.2 9.4a3.2 3.2 0 0 1 2.2-1.9M16 2v4M14 4h4" /></>,
};

const Icon = ({ name }: { name: keyof typeof ICONS }) => (
  <svg viewBox="0 0 20 20" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {ICONS[name]}
  </svg>
);
