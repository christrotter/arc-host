import { useCallback, useEffect, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Popover, Segments, names } from '../controls.tsx';
import { Editor } from '../editor/Editor.tsx';
import { type Legends, Model } from '../model/Model.tsx';
import { Print } from '../print/Print.tsx';
import { boardsOf, keyOf, nameOf } from '../store.ts';
import type { Board, LayerRow, Look } from '../types.ts';
import { stateOf, useOf } from './conditions.ts';
import { Changes } from './Changes.tsx';
import { Layers, useWhen } from './Layers.tsx';
import { State } from './Page.tsx';
import { Pedals } from './Pedals.tsx';

/** How this computer shows the keyboard. It's no setting of the keyboard's, so nothing's saved to that. */
const KEPT = 'keyboard view';
interface View {
  legends: Legends;
  hasPalm: boolean;
}

function useView() {
  const [view, setView] = useState<View>(() => {
    const first: View = { legends: 'printed', hasPalm: true };
    try {
      return { ...first, ...(JSON.parse(localStorage.getItem(KEPT) ?? '{}') as Partial<View>) };
    } catch {
      return first;
    }
  });
  const set = (some: Partial<View>) => {
    const next = { ...view, ...some };
    setView(next);
    localStorage.setItem(KEPT, JSON.stringify(next));
  };
  return [view, set] as const;
}

/** A layer on the keyboard and the pedals. What's opened on it takes their place, with the list's. */
export function Keyboard({ page, layer }: { page: Look; layer: LayerRow }) {
  const { store } = useHere();
  const { open, chosen, board } = useStore();
  const [isPrinting, setPrinting] = useState(false);
  const [{ legends, hasPalm }, setView] = useView();
  const close = useCallback(() => store.openEditor(null), [store]);
  const isEditing = !!open && !!page.editor;
  // what leads to a part, such as the search, goes before the colours
  const isColouring = isPrinting && !isEditing;
  useEffect(() => {
    if (isEditing) setPrinting(false);
  }, [isEditing]);
  useClipboard(isEditing || isColouring);
  return (
    <>
      <Changes
        isSpare={isColouring}
        left={!isColouring && <><h1>{page.title}</h1><When layer={layer} /></>}
        right={!isEditing && !isColouring && (
          <>
            <label className="check"><input type="checkbox" checked={hasPalm} onChange={() => setView({ hasPalm: !hasPalm })} /> Palm rests</label>
            <Segments
              label="Keycaps" options={[{ value: 'printed' as Legends, title: 'As printed' }, { value: 'assigned' as Legends, title: 'What they do' }]}
              on={legends} onPick={(value) => setView({ legends: value })}
            />
            <Button onClick={() => (store.choose([]), setPrinting(true))}>Print colours</Button>
            <Button onClick={() => store.openEditor('layer')}>Layer settings</Button>
          </>
        )}
      />
      <Layers />
      <main className={names({ main: true, devices: true })} inert={isEditing || isColouring}>
        <Model look={page} legends={legends} hasPalm={hasPalm} isAway={isEditing || isColouring} chosen={chosen} onChoose={store.choose} onOpen={store.openEditor} />
        {chosen.length > 0 && !isEditing && <Chosen />}
        <Pedals look={page} legends={legends} isAway={isEditing || isColouring} onOpen={store.openEditor} />
        <Named />
      </main>
      {isColouring && <Print key={board?.id} page={page} board={board?.id ?? null} onClose={() => setPrinting(false)} />}
      {isEditing && <Editor key={page.layer} page={page} editor={page.editor!} open={open} legends={legends} onClose={close} />}
    </>
  );
}

/** ⌘C, ⌘V and Esc, for the keys that are picked together. In a field they're the field's. */
function useClipboard(isEditing: boolean) {
  const { store } = useHere();
  useEffect(() => {
    if (isEditing) return;
    const pressed = (event: KeyboardEvent) => {
      const { chosen, making } = store.get();
      const isOther = event.defaultPrevented || event.altKey || event.ctrlKey || event.shiftKey || !!making;
      if (isOther || chosen.length === 0 || (event.target as Element).matches('input, textarea') || document.querySelector('.popover')) return;
      if (event.metaKey && event.key === 'c') store.copy();
      else if (event.metaKey && event.key === 'v') store.paste();
      else if (!event.metaKey && event.key === 'Escape') store.choose([]);
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', pressed);
    return () => window.removeEventListener('keydown', pressed);
  }, [isEditing, store]);
}

/** What can be done with the keys that are picked together. */
function Chosen() {
  const { store } = useHere();
  const { chosen, copied } = useStore();
  return (
    <div className="chosen-bar" role="group" aria-label="Selected keys">
      <span>{chosen.length} selected</span>
      <Button isSmall onClick={() => store.openEditor({ part: chosen[0]! })}>Edit</Button>
      <Button isSmall title="⌘C" onClick={store.copy}>Copy</Button>
      <Button isSmall title="⌘V" disabled={!copied} onClick={store.paste}>Paste{copied && ` ${copied.parts.length}`}</Button>
      <Button isSmall look="danger" onClick={store.resetChosen}>Reset to default</Button>
      <Button isSmall look="plain" aria-label="Clear selection" title="Esc" onClick={() => store.choose([])}>✕</Button>
    </div>
  );
}

/** What the keyboard is called and its ID, and whether it's there. With two, the other one can be put in its place. */
function Named() {
  const { store } = useHere();
  const state = useStore();
  const all = boardsOf(state).filter((one) => one.product === 'keyboard');
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const on = state.board;
  const howIs = (one: Board) => stateOf(state.status?.boards.includes(one) ? one : undefined, state);
  if (!on) return null;
  const label = <State words={nameOf(on)} kind={howIs(on).kind} />;
  if (all.length < 2) return <span className="named" title={howIs(on).words}>{label}</span>;
  return (
    <span className="named">
      <Button look="plain" title={howIs(on).words} aria-haspopup="menu" aria-expanded={!!anchor} data-menu="keyboards" onClick={({ currentTarget }) => setAnchor(anchor ? null : currentTarget.getBoundingClientRect())}>
        {label} ▾
      </Button>
      {anchor && (
        <Popover anchor={anchor} title="Keyboards" isUnder spares='[data-menu="keyboards"]' onClose={() => setAnchor(null)}>
          <div className="body choices">
            {all.map((one) => (
              <button key={keyOf(one)} type="button" className={names({ choice: true, on: one.id === on.id })} onClick={() => (setAnchor(null), store.turnTo(one))}>
                <State words={nameOf(one)} kind={howIs(one).kind} />
                <span className="words">{useOf(one, state)}</span>
              </button>
            ))}
          </div>
        </Popover>
      )}
    </span>
  );
}

const When = ({ layer }: { layer: LayerRow }) => {
  const words = useWhen(layer);
  return <span className="when">{layer.matches?.length ? `Active in: ${words}` : words}</span>;
};
