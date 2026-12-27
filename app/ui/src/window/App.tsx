import { useEffect, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button } from '../controls.tsx';
import { Logs } from '../logs/Logs.tsx';
import type { State, TabName } from '../store.ts';
import { stateOf } from './conditions.ts';
import { DeviceList, DevicePage } from './Devices.tsx';
import { Foot } from './Foot.tsx';
import { InsightsPage } from './Insights.tsx';
import { Keyboard } from './Keyboard.tsx';
import { KeycodeList, KeycodePage } from './Keycodes.tsx';
import { Layers } from './Layers.tsx';
import { SettingsPage } from './Settings.tsx';
import { TABS, Top } from './Top.tsx';
import { TrackballPage } from './Trackball.tsx';
import { Welcome } from './Welcome.tsx';
import { useTheme } from './useTheme.ts';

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
  return (
    <div className="window">
      <Top />
      {isNew && state.tab === 'keyboard' ? <Welcome onDone={() => setIsNew(false)} /> : <Shown tab={state.tab} state={state} />}
      <Foot />
    </div>
  );
}

/** The list at the left, and what's picked in it. */
function Shown({ tab, state }: { tab: TabName; state: State }) {
  const { page } = state;
  const layer = page?.layers.find(({ name }) => name === page.layer);
  const empty = <main className="main"><Empty state={state} /></main>;
  switch (tab) {
    case 'keycodes':
      return <><KeycodeList />{page ? <KeycodePage /> : empty}</>;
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
    default:
      return <><Layers />{page && layer ? <Keyboard page={page} layer={layer} /> : empty}</>;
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
          <p>It’s what talks to the keyboard, also while this window is closed.</p>
          <Button look="main-one" onClick={() => shell.start().catch((why) => store.tell(String(why)))}>Start it</Button>
        </>
      )}
      {service === 'here' && !now && !status?.away && <p>Plug the keyboard in, and its layers are here.</p>}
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
      if (altKey) {
        // the tab before or after, round and round, as browsers have it
        const step = { ArrowLeft: -1, ArrowRight: 1 }[key];
        if (!step) return;
        const at = TABS.findIndex(({ value }) => value === store.get().tab);
        store.openTab(TABS.at((at + step) % TABS.length)!.value);
        event.preventDefault();
        return;
      }
      const isText = (target instanceof HTMLInputElement && target.type === 'text') || target instanceof HTMLTextAreaElement;
      const tab = TABS.find((one, i) => !shiftKey && (key === String(i + 1) || (key === ',' && one.value === 'settings')));
      if (tab) store.openTab(tab.value);
      else if (key === 's' && !shiftKey) store.save();
      else if (key === 'f' && !shiftKey) document.querySelector<HTMLElement>('[data-search]')?.focus();
      // what's in a field has an Undo of its own
      else if (key === 'z' && !(isText && target.value)) shiftKey ? store.redo() : store.undo();
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', pressed);
    return () => window.removeEventListener('keydown', pressed);
  }, [store]);
}
