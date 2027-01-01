import { useEffect, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button } from '../controls.tsx';
import { KeycodeMenu } from '../editor/Menu.tsx';
import { Logs } from '../logs/Logs.tsx';
import type { State, TabName } from '../store.ts';
import { stateOf } from './conditions.ts';
import { Changes } from './Changes.tsx';
import { DeveloperPage } from './Developer.tsx';
import { DeviceList, DevicePage } from './Devices.tsx';
import { InsightsPage } from './Insights.tsx';
import { Keyboard } from './Keyboard.tsx';
import { Layers } from './Layers.tsx';
import { SettingsPage } from './Settings.tsx';
import { Top, tabsOf } from './Top.tsx';
import { TrackballPage } from './Trackball.tsx';
import { Welcome } from './Welcome.tsx';
import { useTheme } from './useTheme.ts';

/** The pages with nothing to save to the keyboard. */
const SPARE: TabName[] = ['settings', 'insights', 'logs', 'developer'];

export function App() {
  const { shell } = useHere();
  const state = useStore();
  const isWorn = useTheme();
  useKeys();
  // it's off only before the first time, or once the user has turned it off
  const [isNew, setIsNew] = useState(false);
  useEffect(() => void shell.login().then((login) => setIsNew(login === 'off'), () => {}), [shell]);
  // a page that's on the way comes at once
  const isReady = isWorn && !(!state.page && isOnTheWay(state));
  useEffect(() => {
    if (isReady) void shell.ready();
  }, [isReady, shell]);

  if (!isWorn) return null;
  // the keyboard's page has its title and its switches in the same line
  const hasOwnBar = state.tab === 'keyboard' && !isNew && !!state.page?.layers.some(({ name }) => name === state.page!.layer);
  return (
    <div className="window">
      <Top />
      {!hasOwnBar && <Changes isSpare={SPARE.includes(state.tab)} />}
      {isNew && state.tab === 'keyboard' ? <Welcome onDone={() => setIsNew(false)} /> : <Shown tab={state.tab} state={state} />}
      {state.making && !state.making.host && <div className="alone"><KeycodeMenu /></div>}
    </div>
  );
}

/** The list at the left, and what's picked in it. */
function Shown({ tab, state }: { tab: TabName; state: State }) {
  const { page } = state;
  const layer = page?.layers.find(({ name }) => name === page.layer);
  const empty = <main className="main"><Empty state={state} /></main>;
  switch (tab) {
    case 'devices':
      return <><DeviceList /><DevicePage /></>;
    case 'trackball':
      return state.board?.id ? <TrackballPage key={state.board.id} board={state.board} /> : <main className="main whole"><Empty state={state} /></main>;
    case 'insights':
      return state.board?.id ? <InsightsPage key={state.board.id} board={state.board} /> : <main className="main whole"><Empty state={state} /></main>;
    case 'logs':
      return <Logs />;
    case 'settings':
      return <SettingsPage />;
    case 'developer':
      // the folder can go while it's on show
      return state.status?.settings.firmware ? <DeveloperPage /> : <SettingsPage />;
    default:
      return page && layer ? <Keyboard page={page} layer={layer} /> : <><Layers />{empty}</>;
  }
}

/** The keyboard on show, or one that could be. */
const keyboardOf = ({ status, board }: State) =>
  status?.boards.find(({ id }) => id === board?.id) ?? status?.boards.find(({ product }) => product === 'keyboard');

const isOnTheWay = (state: State) => state.service === 'here' && keyboardOf(state)?.stage === 'ready' && !state.trouble;

/** What's there instead of a board: why there's none, and what would help. */
function Empty({ state }: { state: State }) {
  const { service, status, trouble } = state;
  const { shell, store } = useHere();
  if (isOnTheWay(state)) return null;
  const now = keyboardOf(state);
  const { words } = stateOf(now, state);
  return (
    <div className="empty">
      <h1>{words}</h1>
      {service === 'gone' && (
        <>
          <Button look="main-one" onClick={() => shell.start().catch((why) => store.tell(String(why)))}>Start host service</Button>
        </>
      )}
      {service === 'here' && !now && !status?.away && <p>No keyboard plugged in.</p>}
      {now?.stage === 'ready' && trouble && <p>{trouble}</p>}
    </div>
  );
}

/** The window's own shortcuts. */
function useKeys() {
  const { store } = useHere();
  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      if (!event.metaKey || event.ctrlKey || event.defaultPrevented) return;
      const { target, key, shiftKey, altKey } = event;
      const tabs = tabsOf(store.get());
      if (altKey) {
        // the tab before or after, round and round, as browsers have it
        const step = { ArrowLeft: -1, ArrowRight: 1 }[key];
        if (!step) return;
        const at = tabs.findIndex(({ value }) => value === store.get().tab);
        store.openTab(tabs.at((at + step) % tabs.length)!.value);
        event.preventDefault();
        return;
      }
      const isText = (target instanceof HTMLInputElement && target.type === 'text') || target instanceof HTMLTextAreaElement;
      const tab = tabs.find((one, i) => !shiftKey && (key === String(i + 1) || (key === ',' && one.value === 'settings')));
      if (tab) store.openTab(tab.value);
      else if (key === 's' && !shiftKey) store.save();
      else if (key === 'f' && !shiftKey) document.querySelector<HTMLElement>('[data-search]')?.focus();
      // what's in a field has an Undo of its own
      else if (key === 'z' && !(isText && target.value)) shiftKey ? store.redo() : store.undo();
      else if (key === 'y' && !shiftKey && !(isText && target.value)) store.redo();
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', pressed);
    return () => window.removeEventListener('keydown', pressed);
  }, [store]);
}
