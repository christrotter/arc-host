import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button } from '../controls.tsx';
import { Editor } from '../editor/Editor.tsx';
import type { State } from '../store.ts';
import type { At, LayerRow, Open } from '../types.ts';
import { Boards } from './Boards.tsx';
import { Foot } from './Foot.tsx';
import { Layers, useWhen } from './Layers.tsx';
import { Top, stateOf } from './Top.tsx';
import { useTheme } from './useTheme.ts';

export function App() {
  const { store, shell } = useHere();
  const state = useStore();
  const { page, open } = state;
  const worn = useTheme();
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  /** the leds of an encoder that are on show */
  const [turn, setTurn] = useState(0);
  const layerButton = useRef<HTMLButtonElement>(null);
  const layer = page?.layers.find(({ name }) => name === page.layer);

  useKeys();
  useLayoutEffect(() => {
    if (open === 'layer') setAnchor(layerButton.current?.getBoundingClientRect() ?? null);
  }, [open]);
  const show = useCallback((next: Open | null) => {
    setTurn(0);
    store.openEditor(next);
  }, [store]);
  const goTo = ({ layer: to, part, field }: At) => {
    store.show(to!);
    show(part ? { part } : field === 'trackball' ? { ball: 'left' } : 'layer');
  };

  const isEmpty = !page || !layer;
  // a page that's on the way comes at once
  const isReady = !!worn && !(isEmpty && isOnTheWay(state));
  useEffect(() => {
    if (isReady) void shell.ready();
  }, [isReady, shell]);

  if (!worn) return null;
  return (
    <div className="window">
      <Top />
      <Layers />
      {!isEmpty ? (
        <main className="main">
          <header>
            <h1>{page.title}</h1>
            <When layer={layer} />
            <Button ref={layerButton} isOn={open === 'layer'} onClick={() => show(open === 'layer' ? null : 'layer')}>
              The layer’s settings
            </Button>
          </header>
          <Boards look={page} worn={worn} open={open} turn={turn} onOpen={show} onAnchor={setAnchor} />
        </main>
      ) : (
        <main className="main"><Empty state={state} /></main>
      )}
      <Foot onGo={goTo} />
      {open && page?.editor && anchor && (
        <Editor
          key={`${page.layer} ${JSON.stringify(open)}`} editor={page.editor} open={open} anchor={anchor}
          words={open === 'layer' ? null : ('part' in open ? page.parts[open.part]?.words : page.balls[open.ball === 'left' ? 0 : 1].words) ?? null}
          onTurn={setTurn} onClose={() => show(null)}
        />
      )}
    </div>
  );
}

const When = ({ layer }: { layer: LayerRow }) => {
  const words = useWhen(layer);
  return <span className="when">{layer.matches ? `While in front: ${words}` : words}</span>;
};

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
      if (!event.metaKey || event.ctrlKey || event.altKey || event.defaultPrevented) return;
      const typed = event.target instanceof HTMLInputElement && event.target.type === 'text' ? event.target.value : '';
      if (event.key === 's' && !event.shiftKey) store.save();
      // what's in a field has an Undo of its own
      else if (event.key === 'z' && !typed) event.shiftKey ? store.redo() : store.undo();
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', pressed);
    return () => window.removeEventListener('keydown', pressed);
  }, [store]);
}
