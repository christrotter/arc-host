// The key's own list of keycodes, short, and the menu over it to make one or change one. There's no page for them.

import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react';

import { Button, names } from '../../ui/src/controls.tsx';
import { CODES, codeOf } from './data.ts';
import { Colours, Slider } from './fields.tsx';

export type Step = { is: 'key' | 'text' | 'wait'; value: string };
export type Kind = 'text' | 'macro' | 'combo' | 'modTap' | 'layerTap' | 'tapHold' | 'layer' | 'oneShot' | 'alias';
/** A keycode of the user's own. What another kind would have stays while the menu is open, so trying one loses nothing. */
export interface Made {
  id: string;
  kind: Kind;
  name: string;
  detail: string;
  text: string;
  steps: Step[];
  mods: string;
  key: string;
  hold: string;
  double: string;
  tapHold: string;
  after: number;
  isSooner: boolean;
  layer: string;
  op: string;
  /** for a key that has it and no colour of its own. null sets nothing */
  led: string | null;
  /** keys that have it, that no sketch sets */
  elsewhere: string[];
}
const EMPTY: Omit<Made, 'id'> = { kind: 'text', name: '', detail: '', text: '', steps: [], mods: '', key: '', hold: '', double: '', tapHold: '', after: 200, isSooner: false, layer: 'NAV', op: 'Hold', led: null, elsewhere: [] };
const made = (name: string, kind: Kind, some: Partial<Made>): Made => ({ ...EMPTY, id: name, name, kind, ...some });
export const FIRST: Made[] = [
  made('HELLO', 'text', { text: 'hello', elsewhere: ['NAV: J key'] }),
  made('SIGN_OFF', 'text', { text: 'Thanks, and have a good one', detail: 'Ends an email', led: '#00ffff' }),
  made('COPY_ALL', 'macro', { steps: [{ is: 'key', value: '⌘ A' }, { is: 'wait', value: '100' }, { is: 'key', value: '⌘ C' }], elsewhere: ['NAV: U key', 'SYMBOLS: U key'] }),
  made('SHOT_AREA', 'combo', { mods: '⇧⌘', key: '4', detail: 'Picture of part of the screen', elsewhere: ['NAV: I key'] }),
  made('ESC_CTRL', 'modTap', { key: '⎋', mods: '⌃', elsewhere: ['QWERTY: left row 3, column 1'] }),
  made('SPC_NAV', 'layerTap', { key: '␣', layer: 'NAV', elsewhere: ['QWERTY: left thumb 1'] }),
  made('SPC_SYM', 'layerTap', { key: '␣', layer: 'SYMBOLS' }),
  made('TAB_PLUS', 'tapHold', { key: '⇥', hold: '⌘ ⇥', double: '⌃ ⇥', elsewhere: ['NAV: H key'] }),
  made('ZOOM_IN', 'combo', { mods: '⌘', key: '+', elsewhere: ['MOUSE: right paddle 1'] }),
  made('ZOOM_OUT', 'combo', { mods: '⌘', key: '-', elsewhere: ['MOUSE: right paddle 2'] }),
  made('NAV_LOCK', 'layer', { layer: 'NAV', op: 'Toggle' }),
  made('SHIFT_ONCE', 'oneShot', { mods: '⇧' }),
];
export interface Library {
  all: Made[];
  /** where one is, in words, with the key that's open */
  usesOf(id: string): string[];
  put(one: Made): void;
  remove(id: string): void;
}

/** Whatever waits for a key gets it before anything else does. */
const TAKES: { now: ((event: KeyboardEvent) => void) | null } = { now: null };
window.addEventListener('keydown', (event) => {
  if (!TAKES.now) return;
  TAKES.now(event);
  event.stopImmediatePropagation();
}, true);

const isMade = (value: string) => value.startsWith('@');
export const madeOf = (library: Library, value: string | null) => (value && isMade(value) ? library.all.find(({ id }) => id === value.slice(1)) : undefined);
const doesWhat = (one: Made): string => {
  const { kind, text, steps, mods, key, hold, double, tapHold, layer, op } = one;
  if (kind === 'text') return text && `Types “${text}”`;
  if (kind === 'macro') return steps.map(({ is, value }) => (is === 'wait' ? `${value} ms` : is === 'text' ? `“${value}”` : value)).join(', ');
  if (kind === 'combo') return key && `${mods} ${key}`.trim();
  if (kind === 'modTap') return key && mods && `Tap for ${key}, hold for ${mods}`;
  if (kind === 'layerTap') return key && `Tap for ${key}, hold for ${layer}`;
  if (kind === 'layer') return `${op}: ${layer}`;
  if (kind === 'oneShot') return mods && `${mods} for the next key`;
  if (kind === 'alias') return key && `Same as ${key}`;
  return [key && `tap for ${key}`, hold && `hold for ${hold}`, double && `double tap for ${double}`, tapHold && `tap, then hold for ${tapHold}`].filter(Boolean).join(', ').replace(/^./, (first) => first.toUpperCase());
};
export const capOf = (library: Library, value: string | null): string => madeOf(library, value)?.name.replaceAll('_', ' ') ?? (value && !isMade(value) ? value : '');
export const saidOf = (library: Library, value: string | null): string => {
  const one = madeOf(library, value);
  if (one) return one.detail || doesWhat(one);
  return value && !isMade(value) ? codeOf(value).title : 'None';
};

/** How many are listed. More aren't looked through, they're searched for. */
const MOST = 10;

/** The list, and the menu that covers it. `value` is what the key has. */
export function Pick({ value, isHold, library, onSet }: { value: string | null; isHold: boolean; library: Library; onSet(value: string): void }) {
  const [typed, setTyped] = useState('');
  const [draft, setDraft] = useState<Made | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const own = madeOf(library, value);
  const found = useMemo(() => {
    const wanted = typed.trim().toLowerCase();
    const all = [
      ...(isHold ? [] : library.all.map((one) => ({ value: `@${one.id}`, cap: one.name.replaceAll('_', ' '), title: one.detail || doesWhat(one), name: one.name }))),
      ...CODES.filter(({ group }) => (isHold ? /Modifiers|Layers/.test(group) : group !== 'Custom')).map(({ cap, title, name }) => ({ value: cap, cap, title, name })),
    ];
    const rank = ({ cap, title, name }: (typeof all)[number]) => {
      const words = [cap, title, name].map((one) => one.toLowerCase());
      return words.includes(wanted) ? 0 : words.some((one) => one.startsWith(wanted)) ? 1 : words.some((one) => one.includes(wanted)) ? 2 : 3;
    };
    return wanted ? all.filter((one) => rank(one) < 3).sort((a, b) => rank(a) - rank(b)) : all;
  }, [typed, library.all, isHold]);
  /** only its button keeps it, on the key and in the list */
  const save = (last: Made) => {
    setDraft(null);
    setTyped('');
    const name = last.name || nameFor(last, library.all);
    library.put({ ...last, name });
    onSet(`@${last.id}`);
  };
  if (draft) return <Menu draft={draft} isNew={!library.all.some(({ id }) => id === draft.id)} library={library} onDraft={setDraft} onSave={() => save(draft)} onCancel={() => setDraft(null)} onDelete={() => (setDraft(null), library.remove(draft.id))} />;
  return (
    <div className="codes brief">
      <input
        ref={field} className="field-text" placeholder="Search or type a keycode" aria-label="Search keycodes" value={typed} onChange={({ target }) => setTyped(target.value)}
        onKeyDown={(event) => event.key === 'Enter' && found[0] && (onSet(found[0].value), setTyped(''))}
      />
      <ul>
        {found.slice(0, MOST).map((one) => (
          <li key={one.value}>
            <button type="button" className={names({ pick: true, on: one.value === value })} onClick={() => onSet(one.value)}><b>{one.cap}</b><span>{one.title}</span>{!one.value.startsWith('@') && <i>{one.name}</i>}</button>
          </li>
        ))}
        {!found.length && <li className="note">No match.</li>}
      </ul>
      <div className="ends">
        <span className="note">{found.length > MOST && `${found.length - MOST} more. ${typed ? 'Keep typing' : 'Search'} to find them.`}</span>
        {own && !isHold && <Button onClick={() => setDraft(own)}>Edit keycode</Button>}
        {!isHold && <Button onClick={() => setDraft({ ...EMPTY, id: `own${Date.now()}`, name: asName(found.length ? '' : typed) })}>New keycode</Button>}
      </div>
    </div>
  );
}

const asName = (text: string) => text.toUpperCase().replace(/[^A-Z0-9_]+/g, '_').replace(/^[_0-9]+/, '').slice(0, 24);
const nameFor = (one: Made, all: Made[]) => {
  const first = asName(doesWhat(one).replace(/^Types /, '')).replace(/_+$/, '') || 'KEYCODE';
  let name = first;
  for (let i = 2; all.some((it) => it.name === name && it.id !== one.id); i++) name = `${first.slice(0, 21)}_${i}`;
  return name;
};

const KINDS: [Kind, string][] = [
  ['text', 'Text: types text'], ['macro', 'Macro: keys, text, pauses'], ['combo', 'Shortcut: key with modifiers'],
  ['modTap', 'Mod-tap: tap key, hold modifiers'], ['layerTap', 'Layer-tap: tap key, hold layer'], ['tapHold', 'Tap dance: tap, hold, double tap'],
  ['layer', 'Layer key: turns a layer on'], ['oneShot', 'One-shot: for the next key'], ['alias', 'Alias: a second name'],
];

function Menu({ draft, isNew, library, onDraft, onSave, onCancel, onDelete }: {
  draft: Made; isNew: boolean; library: Library; onDraft(one: Made): void; onSave(): void; onCancel(): void; onDelete(): void;
}) {
  const set = (some: Partial<Made>) => onDraft({ ...draft, ...some });
  const uses = library.usesOf(draft.id);
  const isTaken = library.all.some(({ id, name }) => id !== draft.id && name === draft.name);
  const cancel = useRef(onCancel);
  cancel.current = onCancel;
  useEffect(() => {
    // before the editor's own, which would close all of it
    const press = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.stopImmediatePropagation();
      cancel.current();
    };
    window.addEventListener('keydown', press, true);
    return () => window.removeEventListener('keydown', press, true);
  }, []);
  const { kind } = draft;
  const row = (title: string, what: ReactNode) => <label className="row"><span>{title}</span>{what}</label>;
  const key = (title: string, at: 'key' | 'hold' | 'double' | 'tapHold') => row(title, <One value={draft[at]} onSet={(value) => set({ [at]: value })} />);
  const mods = (title: string) => (
    <div className="row"><span>{title}</span><div className="mods">{MODS.map(([sign, name]) => <Button key={sign} isOn={draft.mods.includes(sign)} title={name} onClick={() => set({ mods: MODS.map(([it]) => it).filter((it) => (it === sign) !== draft.mods.includes(it)).join('') })}>{sign}</Button>)}</div></div>
  );
  const layer = () => row('Layer', <select className="field-text" value={draft.layer} onChange={({ target }) => set({ layer: target.value })}>{['MOUSE', 'SYMBOLS', 'NAV'].map((one) => <option key={one}>{one}</option>)}</select>);
  return (
    <div className="making" role="dialog" aria-label={isNew ? 'New keycode' : `Edit ${draft.name}`}>
      <header><h2>{isNew ? 'New keycode' : 'Edit keycode'}</h2><Button look="plain" aria-label="Close" title="Cancel (Esc)" onClick={onCancel}>✕</Button></header>
      {row('Name', <input className="field-text" autoFocus value={draft.name} placeholder={doesWhat(draft) ? nameFor(draft, library.all) : 'Such as COPY_ALL'} onChange={({ target }) => set({ name: asName(target.value) })} />)}
      {isTaken && <p className="bad">Name already in use.</p>}
      {row('Type', <select className="field-text" value={kind} onChange={({ target }) => set({ kind: target.value as Kind })}>{KINDS.map(([one, title]) => <option key={one} value={one}>{title}</option>)}</select>)}
      <div className="does">
        {kind === 'text' && <Text value={draft.text} onType={(text) => set({ text })} />}
        {kind === 'macro' && <Steps steps={draft.steps} onSet={(steps) => set({ steps })} />}
        {kind === 'combo' && <>{mods('With')}{key('Key', 'key')}</>}
        {kind === 'modTap' && <>{key('Tap', 'key')}{mods('Hold')}</>}
        {kind === 'layerTap' && <>{key('Tap', 'key')}{layer()}</>}
        {kind === 'tapHold' && <>{key('Tap', 'key')}{key('Hold', 'hold')}{key('Double tap', 'double')}{key('Tap, then hold', 'tapHold')}</>}
        {kind === 'layer' && <>{layer()}{row('Mode', <select className="field-text" value={draft.op} onChange={({ target }) => set({ op: target.value })}>{['Hold', 'Toggle', 'Switch to', 'Hold or multi-tap', 'Next key only', 'Bottom layer until restart'].map((one) => <option key={one}>{one}</option>)}</select>)}</>}
        {kind === 'oneShot' && mods('Modifiers')}
        {kind === 'alias' && key('Same as', 'key')}
        {['modTap', 'layerTap', 'tapHold'].includes(kind) && (
          <>
            <Slider title="Hold after" value={draft.after} least={100} most={1000} step={25} unit="ms" onSet={(after) => set({ after })} />
            <label className="check"><input type="checkbox" checked={draft.isSooner} onChange={() => set({ isSooner: !draft.isSooner })} /> Sooner if another key is pressed</label>
          </>
        )}
      </div>
      {row('Description', <input className="field-text" value={draft.detail} placeholder={doesWhat(draft) || 'Optional'} onChange={({ target }) => set({ detail: target.value })} />)}
      <Colours title="Default colour" value={draft.led} below={null} onSet={(led) => set({ led })} isSmall />
      {uses.length > 1 && <p className="note" title={uses.join('\n')}>On {uses.length} keys. A change here changes them all.</p>}
      <div className="ends">
        {!isNew && <Button look="danger" title={uses.length ? `Also from ${uses.length} key${uses.length > 1 ? 's' : ''}` : undefined} onClick={onDelete}>Delete</Button>}
        <span className="grow" />
        <Button look="plain" onClick={onCancel}>Cancel</Button>
        <Button look="main-one" disabled={!doesWhat(draft) || isTaken} onClick={onSave}>{isNew ? 'Add to this key' : 'Save'}</Button>
      </div>
    </div>
  );
}

const MODS = [['⌃', 'Control'], ['⌥', 'Option'], ['⇧', 'Shift'], ['⌘', 'Command']] as const;

/** One key in a keycode: the next that's pressed. */
function One({ value, onSet }: { value: string; onSet(value: string): void }) {
  const [isTaking, setTaking] = useState(false);
  useEffect(() => {
    if (!isTaking) return;
    const press = (event: KeyboardEvent) => {
      if (['Meta', 'Shift', 'Alt', 'Control'].includes(event.key)) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      setTaking(false);
      if (event.key !== 'Escape') onSet(pressed(event));
    };
    TAKES.now = press;
    return () => void (TAKES.now = null);
  }, [isTaking, onSet]);
  return (
    <span className="inline">
      <input className="field-text" value={value} placeholder="Type or record a key" onChange={({ target }) => onSet(target.value.toUpperCase())} />
      <Button className={names({ record: true, waits: isTaking })} onClick={() => setTaking(!isTaking)}>{isTaking ? 'Press a key...' : 'Record'} <i /></Button>
    </span>
  );
}

const isLikeAPassword = (text: string) => text.length >= 8 && !/\s/.test(text) && /[a-z]/i.test(text) && /[^a-z]|[a-z][A-Z]|[A-Z][a-z]+[A-Z]/.test(text);

function Text({ value, onType }: { value: string; onType(text: string): void }) {
  return (
    <>
      <textarea className="field-text" rows={4} value={value} placeholder="Text to type" aria-label="Text to type" onChange={({ target }) => onType(target.value)} />
      {isLikeAPassword(value) && <p className="bad">Looks like a password. Stored as plain text on the keyboard and in backups.</p>}
    </>
  );
}

const pressed = (event: KeyboardEvent) => {
  const key = ({ ' ': '␣', Enter: '↩', Backspace: '⌫', Tab: '⇥' } as Record<string, string>)[event.key] ?? event.key.toUpperCase();
  const mods = [event.ctrlKey && '⌃', event.altKey && '⌥', event.shiftKey && '⇧', event.metaKey && '⌘'].filter(Boolean).join('');
  return mods ? `${mods} ${key}` : key;
};

function Steps({ steps, onSet }: { steps: Step[]; onSet(steps: Step[]): void }) {
  /** what's pressed is added at the end, or is put in one step */
  const [taking, setTaking] = useState<'end' | number | null>(null);
  const [dragged, setDragged] = useState<number | null>(null);
  const now = useRef(steps);
  now.current = steps;
  useEffect(() => {
    if (taking === null) return;
    const press = (event: KeyboardEvent) => {
      if (['Meta', 'Shift', 'Alt', 'Control'].includes(event.key)) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.key === 'Escape') return setTaking(null);
      const step: Step = { is: 'key', value: pressed(event) };
      if (taking === 'end') return onSet([...now.current, step]);
      onSet(now.current.map((it, i) => (i === taking ? step : it)));
      setTaking(null);
    };
    TAKES.now = press;
    return () => void (TAKES.now = null);
  }, [taking, onSet]);
  const put = (i: number, value: string) => onSet(steps.map((step, at) => (at === i ? { ...step, value } : step)));
  const over = (to: number) => {
    if (dragged === null || dragged === to) return;
    const next = [...steps];
    next.splice(to, 0, next.splice(dragged, 1)[0]!);
    setDragged(to);
    onSet(next);
  };
  const add = (step: Step) => onSet([...steps, step]);
  return (
    <>
      <ol className="steps" aria-label="Steps">
        {steps.map((step, i) => (
          <li key={i} className={names({ dragged: dragged === i })} draggable onDragStart={() => setDragged(i)} onDragOver={(event) => (event.preventDefault(), over(i))} onDragEnd={() => setDragged(null)}>
            <span className="grip" title="Drag to move" aria-hidden="true">⠿</span>
            {step.is === 'key' && <Button className="cap" isOn={taking === i} title="Click, then press another key" onClick={() => setTaking(taking === i ? null : i)}>{taking === i ? 'Press a key...' : step.value}</Button>}
            {step.is === 'text' && <input className="field-text" value={step.value} placeholder="Text to type" aria-label="Text to type" onChange={({ target }) => put(i, target.value)} />}
            {step.is === 'wait' && <label className="wait">Pause <input className="field-text" type="number" min="0" max="10000" step="50" value={step.value} onChange={({ target }) => put(i, target.value)} /> ms</label>}
            <button type="button" className="star" title="Remove" aria-label="Remove" onClick={() => onSet(steps.filter((_, at) => at !== i))}>✕</button>
          </li>
        ))}
        {!steps.length && taking !== 'end' && <li className="note">Record the keys, or add steps one by one.</li>}
        {taking === 'end' && <li className="note waits">Press keys. Each one is added. Esc to stop.</li>}
      </ol>
      <div className="add">
        <Button className={names({ record: true, waits: taking === 'end' })} onClick={() => setTaking(taking === 'end' ? null : 'end')}>{taking === 'end' ? 'Stop' : 'Record keys'} <i /></Button>
        <Button onClick={() => add({ is: 'text', value: '' })}>+ Text</Button>
        <Button onClick={() => add({ is: 'wait', value: '100' })}>+ Pause</Button>
      </div>
    </>
  );
}
