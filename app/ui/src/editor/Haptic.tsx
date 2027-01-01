// The input for a haptic: a list that plays each one as the user goes through it.

import { useEffect, useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import type { Row } from '../types.ts';

/** Those with a star until the user gives others one. */
const STARS = ['SHARP_CLICK_100'];
/** How many of those that were picked come first. */
const RECENT = 6;
/** How long the pointer rests on one before it plays, in ms. */
const REST = 130;

export function HapticInput({ row, half, hasList = false, onSet }: { row: Row; half: string | null; hasList?: boolean; onSet(value: string): void }) {
  const { store, shell } = useHere();
  const { about, board, status } = useStore();
  const [isOpen, setOpen] = useState(hasList);
  /** all of them, and not only those with a star */
  const [isAll, setAll] = useState(false);
  const [at, setAt] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const recent = status?.settings.app.haptics ?? [];
  const all = about?.haptics ?? [];
  const stars = status?.settings.app.stars ?? STARS;
  const every = all.flatMap(({ effects }) => effects);
  const named = (some: string[]) => some.flatMap((name) => every.find(({ value }) => value === name) ?? []);
  const groups = [{ title: 'Starred', effects: named(stars) }, { title: 'Recent', effects: hasList ? [] : named(recent) }, ...(isAll ? all : [])]
    .filter(({ effects }) => effects.length > 0);
  // one that's in two groups is there twice
  const flat = groups.flatMap(({ effects }, group) => effects.map((effect) => ({ ...effect, key: `${group} ${effect.value}` })));

  const play = (effect: string) => {
    if (board?.id && store.isThere()) shell.ask({ do: 'play', board: board.id, effect, half }).catch(() => {});
  };
  useEffect(() => {
    const effect = flat.find(({ key }) => key === at)?.value;
    if (!isOpen || !effect) return;
    const rest = setTimeout(() => play(effect), REST);
    return () => clearTimeout(rest);
  }, [at, isOpen]);
  useEffect(() => {
    if (isOpen && !hasList) list.current?.focus();
  }, [isOpen]);

  const pick = (effect: string) => {
    onSet(effect);
    setOpen(hasList);
    store.set({ haptics: [effect, ...recent.filter((one) => one !== effect)].slice(0, RECENT) });
  };
  if (!isOpen) return <div><Button isSmall onClick={() => setOpen(true)}>{row.own === null ? 'Choose...' : 'Change...'}</Button></div>;
  return (
    <div
      className="choices" ref={list} role="listbox" aria-label="Haptics" tabIndex={0}
      onKeyDown={(event) => {
        const now = flat.findIndex(({ key }) => key === at);
        const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
        if (step) {
          const next = flat[Math.max(0, Math.min(flat.length - 1, now + step))]!;
          setAt(next.key);
          list.current?.querySelector(`[data-key="${next.key}"]`)?.scrollIntoView({ block: 'nearest' });
        } else if (event.key === 'Enter' && flat[now]) pick(flat[now].value);
        else if (event.key === 'Escape' && !hasList) setOpen(false);
        else return;
        event.preventDefault();
      }}
    >
      {groups.map(({ title, effects }, group) => (
        <div key={title}>
          {title && groups.length > 1 && <h4>{title}</h4>}
          {effects.map(({ value, title: words }) => {
            const key = `${group} ${value}`;
            return (
              <div key={key} className="starred">
                <button
                  data-key={key} type="button" role="option" tabIndex={-1} aria-selected={value === row.own}
                  className={names({ choice: true, on: value === row.own, below: row.own === null && value === row.now, at: key === at })}
                  onPointerEnter={() => setAt(key)} onPointerLeave={() => setAt(null)} onClick={() => pick(value)}
                >
                  <span className="words">{words}</span>
                </button>
                <button
                  type="button" className="star" tabIndex={-1} aria-pressed={stars.includes(value)} title={stars.includes(value) ? 'Remove star' : 'Star'}
                  onClick={() => store.set({ stars: stars.includes(value) ? stars.filter((one) => one !== value) : [...stars, value] })}
                >
                  {stars.includes(value) ? '★' : '☆'}
                </button>
              </div>
            );
          })}
        </div>
      ))}
      {!isAll && every.length > 0 && <button type="button" className="choice more" onClick={() => setAll(true)}>Show all {every.length}</button>}
    </div>
  );
}
