// The search at the top of the window: its pages, the layers and the devices by their names, and through the core what's
// on the keys, the keycodes and the keyboard's settings.

import { useEffect, useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Text, names } from '../controls.tsx';
import { type Part, type State, type Store, type TabName, boardsOf, keyOf, titleOf } from '../store.ts';
import type { Found } from '../types.ts';
import { tabsOf } from './Top.tsx';

interface Hit {
  title: string;
  words: string;
  go(): void;
}

/** The pages' own tabs, and what's on them. */
const INSIDE: { tab: TabName; name: string; has: string[] }[] = [
  { tab: 'trackball', name: 'Overview', has: ['Cleaning', 'Reminder Schedule', 'Record motion'] },
  { tab: 'trackball', name: 'Experiments', has: ['Change from clean', 'Recorded days'] },
  { tab: 'metrics', name: 'Graphs', has: ['Scan rate', 'Per day', 'Time per app layer'] },
  { tab: 'metrics', name: 'Logs', has: ['Errors'] },
  { tab: 'settings', name: 'General', has: ['Service', 'Updates', 'Permissions'] },
  { tab: 'settings', name: 'Appearance', has: ['Theme', 'Mode', 'Palettes', 'Dark', 'Light'] },
  { tab: 'settings', name: 'Data', has: ['Folders', 'Metrics storage total', 'Log storage total'] },
];
const OF_DEVICES: { name: Part; has: string[] }[] = [
  { name: 'Firmware', has: ['Backups', 'Install', 'Template'] },
  { name: 'Config', has: [] },
  { name: 'Haptic', has: ['Motor', 'Haptics'] },
  { name: 'Other', has: ['Demo', 'About'] },
];

/** Whether one of its words starts like that. */
const fits = (text: string, wanted: string) => ` ${text.toLowerCase()}`.includes(` ${wanted}`);

function inWindow(state: State, store: Store, typed: string): Hit[] {
  const wanted = typed.trim().toLowerCase();
  if (!wanted) return [];
  const all = tabsOf(state);
  const titleFor = (tab: TabName) => all.find(({ value }) => value === tab)?.title ?? '';
  const named = (title: string, words: string, go: () => void): Hit[] => (fits(title, wanted) ? [{ title, words, go }] : []);
  return [
    ...(state.page?.layers ?? []).flatMap(({ name, title }) => named(title, 'Layer', () => store.show(name))),
    ...all.flatMap(({ value, title }) => named(title, 'Page', () => store.openTab(value))),
    ...INSIDE.flatMap(({ tab, name, has }) =>
      [name, ...has].flatMap((title) => named(title, title === name ? titleFor(tab) : `${titleFor(tab)}, ${name}`, () => store.openTabOf(tab, name)))),
    ...OF_DEVICES.flatMap(({ name, has }) =>
      [name, ...has].flatMap((title) => named(title, title === name ? 'Devices' : `Devices, ${name}`, () => (store.showDevice(null), store.showPart(name))))),
    ...boardsOf(state).flatMap((board) => named(titleOf(board, state), 'Device', () => store.showDevice(keyOf(board)))),
    ...named('WLED', 'Device', () => store.showDevice('wled')),
  ];
}

/** The core is asked once the user stops typing for this long, in ms. */
const REST = 80;

export function Search() {
  const { store } = useHere();
  const state = useStore();
  const field = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const [typed, setTyped] = useState('');
  const [found, setFound] = useState<{ typed: string; all: Found[] }>({ typed: '', all: [] });
  const [at, setAt] = useState(0);
  const [isOpen, setOpen] = useState(false);
  useEffect(() => {
    if (!typed.trim()) return;
    let isOver = false;
    const timer = setTimeout(() => {
      store.find(typed).then((all) => isOver || setFound({ typed, all }), () => isOver || setFound({ typed, all: [] }));
    }, REST);
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  }, [typed, store]);
  useEffect(() => {
    if (!isOpen) return;
    const pressed = ({ target }: PointerEvent) => void (box.current?.contains(target as Element) || setOpen(false));
    window.addEventListener('pointerdown', pressed);
    return () => window.removeEventListener('pointerdown', pressed);
  }, [isOpen]);

  const isAsked = found.typed === typed;
  const hits: Hit[] = !typed.trim() ? [] : [
    ...inWindow(state, store, typed),
    // what was found for the letters before stays until there's something newer
    ...found.all.map(({ at: place, title, words }) => ({ title, words, go: () => store.goTo(place) })),
  ];
  const on = Math.min(at, hits.length - 1);
  const close = () => {
    setOpen(false);
    setTyped('');
    setFound({ typed: '', all: [] });
    field.current?.blur();
  };
  const go = (hit: Hit) => (close(), hit.go());
  return (
    <div className="search" role="search" ref={box}>
      <Text
        value={typed} field={field} placeholder="Search" aria-label="Search" title="⌘K" data-find role="combobox" aria-expanded={isOpen && hits.length > 0}
        aria-controls="found" aria-activedescendant={isOpen && hits[on] ? `found-${on}` : undefined}
        onFocus={() => setOpen(true)} onType={(text) => (setTyped(text), setAt(0), setOpen(true))}
        onKeyDown={(event) => {
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (step) setAt(Math.max(0, Math.min(hits.length - 1, on + step)));
          else if (event.key === 'Escape') close();
          else if (event.key === 'Enter' && hits[on]) go(hits[on]);
          else return;
          event.preventDefault();
        }}
      />
      {isOpen && typed.trim() && (hits.length > 0 || isAsked) && (
        <div className="found" id="found" role="listbox" aria-label="Results">
          {hits.map((hit, i) => (
            <button
              key={i} id={`found-${i}`} type="button" role="option" aria-selected={i === on} tabIndex={-1} className={names({ on: i === on })}
              ref={i === on ? (one) => one?.scrollIntoView({ block: 'nearest' }) : undefined} onClick={() => go(hit)}
            >
              <b>{hit.title}</b><span>{hit.words}</span>
            </button>
          ))}
          {hits.length === 0 && <p className="none">No match.</p>}
        </div>
      )}
    </div>
  );
}
