import { useCallback, useMemo, useState } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { LAYERS, looks as made, titleOf } from './data.ts';
import { Editor, shownOn } from './editors.tsx';
import { type History, type Keep, useHistory } from './history.ts';
import type { Look } from './lights.ts';
import { Picture } from './Picture.tsx';

const TABS = ['Keyboard', 'Keycodes', 'Devices', 'Trackball', 'Metrics', 'Settings'];

type Legends = 'printed' | 'assigned';

/** The app's window with nothing behind it, to see an editor where it would be. */
export function Window({ start = null, isWide = true }: { start?: string | null; isWide?: boolean }) {
  const [part, setPart] = useState(start);
  const [layer, setLayer] = useState(LAYERS[0]!);
  const history = useHistory(layer.name, useCallback((name: string) => setLayer(LAYERS.find((one) => one.name === name)!), []));
  const { now, change } = history;
  const looks = useMemo(() => Object.fromEntries(Object.entries(made(layer.name)).map(([key, look]) => [key, (now[`${layer.name}/${key}/look`] as Look | undefined) ?? look])), [now, layer]);
  const [legends, setLegends] = useState<Legends>('printed');
  const [hasPalm, setPalm] = useState(true);
  const [over, setOver] = useState<{ part: string; x: number; y: number } | null>(null);
  const close = useCallback(() => setPart(null), []);
  const keep: Keep = (name, first) => {
    const key = `${layer.name}/${part}/${name}`;
    return [(now[key] as typeof first | undefined) ?? first, (value) => change((was) => ({ ...was, [key]: value }))];
  };
  const row = (one: (typeof LAYERS)[number]) => (
    <button key={one.name} type="button" className={names({ layer: true, on: one === layer })} onClick={() => setLayer(one)}>
      <i style={{ background: one.colour }} /><span><b>{one.name}</b><small>{one.when}</small></span>
    </button>
  );
  return (
    <div className={names({ frame: true, app: true, wide: isWide, editing: !!part })}>
      <div className="bar"><b>Arc Host</b><span className="state">Connected</span><nav>{TABS.map((tab, i) => <span key={tab} className={i ? '' : 'on'}>{tab}</span>)}</nav></div>
      <aside>
        <h2>Layers</h2>
        {LAYERS.filter(({ isApp }) => !isApp).map(row)}
        <h2>App layers</h2>
        {LAYERS.filter(({ isApp }) => isApp).map(row)}
      </aside>
      <header className="strip">
        <div className="which"><h1>{layer.name}</h1><span className="note">{layer.when}</span></div>
        <Saving {...history} />
        <div className="shows">
          <label className="check"><input type="checkbox" checked={hasPalm} onChange={() => setPalm(!hasPalm)} /> Palm rests</label>
          <Segments label="Keycaps" options={[{ value: 'printed' as Legends, title: 'As printed' }, { value: 'assigned' as Legends, title: 'What they do' }]} on={legends} onPick={setLegends} />
          <Button>Layer settings</Button>
        </div>
      </header>
      <main>
        <Picture {...shownOn(layer)} label="The keyboard" part={null} looks={looks} legends={legends} hasPalm={hasPalm} background={null} onPick={(one) => (setOver(null), setPart(one))} onHover={(one, x, y) => setOver(one ? { part: one, x, y } : null)} />
      </main>
      {over && !part && <div className="tip" style={{ top: over.y + 16, ...(over.x > innerWidth - 200 ? { right: innerWidth - over.x + 10 } : { left: over.x + 14 }) }}><b>{over.part.endsWith('PANEL') ? 'LED panel' : looks[over.part]?.text || 'None'}</b>{titleOf(over.part)}</div>}
      {part && (
        <div className="cover">
          <Editor
            part={part} layer={layer} looks={looks} legends={legends} keep={keep} onPart={setPart} onClose={close}
            onLook={(one, look) => change((was) => ({ ...was, [`${layer.name}/${one}/look`]: look }))}
          />
        </div>
      )}
    </div>
  );
}

/** In the middle over the picture, where the eye is. At the bottom of the window nobody saw them. */
function Saving({ undo, redo, unsaved, saves, step, save, load }: History) {
  const [isOpen, setOpen] = useState(false);
  return (
    <div className="saving" role="group" aria-label="Changes">
      <span className={names({ note: true, waits: unsaved > 0 })} role="status">{unsaved ? `${unsaved} unsaved change${unsaved > 1 ? 's' : ''}` : 'Saved.'}</span>
      <Button disabled={!undo.length} title="⌘Z" onClick={() => step('undo')}>Undo</Button>
      <Button disabled={!redo.length} title="⇧⌘Z or ⌘Y" onClick={() => step('redo')}>Redo</Button>
      <span className="saves">
        <Button disabled={!unsaved && saves.length < 2} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>Load previous save</Button>
        {isOpen && (
          <ul>
            {saves.map(({ at, kept }, i) => (
              <li key={at.getTime()}><button type="button" className="pick" onClick={() => (load(kept), setOpen(false))}>{at.toLocaleTimeString()}{i ? '' : ' (last save)'}</button></li>
            ))}
          </ul>
        )}
      </span>
      <Button look="main-one" disabled={!unsaved} title="⌘S" onClick={save}>Save to keyboard</Button>
    </div>
  );
}
