import { useCallback, useMemo, useState } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { LAYERS, type Layer, MARKS, type Mark, looks as made, titleOf } from './data.ts';
import { Editor, shownOn } from './editors.tsx';
import { FIRST, type Library, type Made, capOf, madeOf } from './actions.tsx';
import { type History, type Keep, useHistory } from './history.ts';
import type { Look } from './looks.ts';
import { Key, Marks, Said } from './Marks.tsx';
import { Picture } from './Picture.tsx';

export const TABS = ['Keyboard', 'Devices', 'Trackball', 'Metrics', 'Settings'];

type Legends = 'printed' | 'assigned';

/** The app's window with nothing behind it, to see an editor where it would be. */
export function Window({ start = null, on = 'QWERTY', isWide = true }: { start?: string | null; on?: string; isWide?: boolean }) {
  const [part, setPart] = useState(start);
  const [name, setLayer] = useState(on);
  const history = useHistory(name, setLayer);
  const { now, change, edited } = history;
  /** with what's set for the layer itself */
  const layers = useMemo(() => LAYERS.map((one): Layer => {
    const own = <V,>(what: string) => now[`${one.name}/R_LAYER/${what}`] as V | undefined;
    // the mouse layer never has the screen
    return { ...one, colour: own<string | null>('colour') ?? one.colour, screen: (one.name !== 'MOUSE' && own<string>('label')) || one.screen };
  }), [now]);
  const layer = layers.find((one) => one.name === name)!;
  const looks = useMemo(() => Object.fromEntries(Object.entries(made(layer.name)).map(([key, look]) => [key, (now[`${layer.name}/${key}/look`] as Look | undefined) ?? look])), [now, layer.name]);
  const marks = useMemo(() => marksOf(layer.name, edited, now), [layer.name, edited, now]);
  const [legends, setLegends] = useState<Legends>('printed');
  /** the quiet ones are for whoever looks at what the keys do */
  const shownMarks = legends === 'assigned' ? marks : Object.fromEntries(Object.entries(marks).map(([key, all]) => [key, all.filter((one) => one === 'unsaved' || one === 'problem')]));
  const [hasPalm, setPalm] = useState(true);
  const [over, setOver] = useState<{ part: string; x: number; y: number } | null>(null);
  const close = useCallback(() => setPart(null), []);
  const keep: Keep = (name, first) => {
    const key = `${layer.name}/${part}/${name}`;
    return [(now[key] as typeof first | undefined) ?? first, (value) => change((was) => ({ ...was, [key]: value }))];
  };
  const all = (now['*/library/all'] as Made[] | undefined) ?? FIRST;
  const library: Library = {
    all,
    usesOf: (id) => {
      const on = Object.entries(now).flatMap(([key, value]) => {
        const [where, which, what] = key.split('/') as [string, string, string];
        const has = what === 'look' ? (value as Look | undefined)?.text === `@${id}` : false;
        return has ? [`${where}: ${titleOf(which)}`] : [];
      });
      return [...new Set([...(all.find((it) => it.id === id)?.elsewhere ?? []), ...on])];
    },
    put: (one) => change((was) => ({ ...was, '*/library/all': all.some(({ id }) => id === one.id) ? all.map((it) => (it.id === one.id ? one : it)) : [one, ...all] })),
    remove: (id) => change((was) => Object.fromEntries([...Object.entries(was).map(([key, value]): [string, unknown] => {
      if (key.endsWith('/look') && (value as Look | undefined)?.text === `@${id}`) return [key, { ...(value as Look), text: '' }];
      return [key, value];
    }), ['*/library/all', all.filter((it) => it.id !== id)]])),
  };
  /** a text or a macro has its name on the cap */
  const seen = Object.fromEntries(Object.entries(looks).map(([key, look]) => [key, look.text.startsWith('@') ? { ...look, text: capOf(library, look.text), led: look.led ?? madeOf(library, look.text)?.led ?? null } : look]));
  const isEdited = (one: Layer) => edited.some((key) => key.startsWith(`${one.name}/`));
  const row = (one: Layer) => (
    <button key={one.name} type="button" className={names({ layer: true, on: one === layer })} onClick={() => setLayer(one.name)}>
      <i style={{ background: one.colour }} /><span><b>{one.name}</b><small>{one.when}</small></span>{isEdited(one) && <em className="spot" title="Unsaved changes" />}
    </button>
  );
  return (
    <div className={names({ frame: true, app: true, wide: isWide, editing: !!part })}>
      <div className="bar"><b>Arc Host</b><span className="state">Connected</span><nav>{TABS.map((tab, i) => <span key={tab} className={i ? '' : 'on'}>{tab}</span>)}</nav></div>
      <aside>
        <h2>Layers</h2>
        {layers.filter(({ isApp }) => !isApp).map(row)}
        <h2>App layers</h2>
        {layers.filter(({ isApp }) => isApp).map(row)}
      </aside>
      <header className="strip">
        <div className="which"><h1>{layer.name}</h1><span className="note">{layer.when}</span></div>
        <Saving {...history} />
        <div className="shows">
          <label className="check"><input type="checkbox" checked={hasPalm} onChange={() => setPalm(!hasPalm)} /> Palm rests</label>
          <Segments label="Keycaps" options={[{ value: 'printed' as Legends, title: 'As printed' }, { value: 'assigned' as Legends, title: 'What they do' }]} on={legends} onPick={setLegends} />
          <Button onClick={() => setPart('R_LAYER')}>Layer settings{edited.some((key) => key.startsWith(`${name}/R_LAYER/`)) && <em className="spot" title="Unsaved changes" />}</Button>
        </div>
      </header>
      <main>
        <Picture {...shownOn(layer)} label="The keyboard" part={null} looks={seen} legends={legends} hasPalm={hasPalm} background={null} onPick={(one) => (setOver(null), setPart(one))} onHover={(one, x, y) => setOver(one ? { part: one, x, y } : null)} />
        {!part && <><Marks of={shownMarks} /><Key of={shownMarks} /></>}
      </main>
      {over && !part && <div className="tip" style={{ top: over.y + 16, ...(over.x > innerWidth - 200 ? { right: innerWidth - over.x + 10 } : { left: over.x + 14 }) }}><b>{over.part.endsWith('PANEL') ? 'LED panel' : seen[over.part]?.text || 'None'}</b>{titleOf(over.part)}<Said marks={marks[over.part] ?? []} /></div>}
      {part && (
        <div className="cover">
          <Editor
            part={part} layer={layer} looks={looks} legends={legends} keep={keep} library={library} ballOf={(ball) => ({ mode: now[`${name}/${ball}/mode`] as string | undefined, speeds: now[`${name}/${ball}/speeds`] as { Scroll: number; Pointer: number } | undefined })} onPart={setPart} onClose={close}
            onLook={(one, look) => change((was) => ({ ...was, [`${layer.name}/${one}/look`]: look }))}
          />
        </div>
      )}
    </div>
  );
}

/** What each part of a layer is marked with. */
function marksOf(layer: string, edited: string[], now: Record<string, unknown>): Record<string, Mark[]> {
  const all: Record<string, Set<Mark>> = {};
  const add = (part: string, mark: Mark) => (all[part.replace(/_PANEL_.*/, '_PANEL')] ??= new Set()).add(mark);
  for (const [mark, parts] of Object.entries(MARKS[layer] ?? {})) for (const part of parts) add(part, mark as Mark);
  for (const key of edited) if (key.startsWith(`${layer}/`)) add(key.split('/')[1]!, 'unsaved');
  for (const [key, value] of Object.entries(now)) {
    const [on, part, what] = key.split('/') as [string, string, string];
    if (on !== layer || value === undefined || value === null) continue;
    add(part, 'changed');
    if (what === 'haptic') add(part, 'haptic');
  }
  return Object.fromEntries(Object.entries(all).map(([part, marks]) => [part, [...marks]]));
}

/** In the middle over the picture, where the eye is. At the bottom of the window nobody saw them. */
export function Saving({ undo, redo, unsaved, saves, step, save, load }: History) {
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
