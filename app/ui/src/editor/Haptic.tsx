// The input for a haptic: a list that plays each one as the user goes through it.

import { useEffect, useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import type { Row } from '../types.ts';

/** How many of those that were picked come first. */
const RECENT = 6;
/** How long the pointer rests on one before it plays, in ms. */
const REST = 130;

export function HapticInput({ row, half, onSet }: { row: Row; half: string | null; onSet(value: string): void }) {
  const { store, shell } = useHere();
  const { about, board, status } = useStore();
  const [isOpen, setOpen] = useState(false);
  const [at, setAt] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const recent = status?.settings.app.haptics ?? [];
  const all = about?.haptics ?? [];
  const every = all.flatMap(({ effects }) => effects);
  const before = recent.flatMap((name) => every.find(({ value }) => value === name) ?? []);
  const groups = before.length > 0 ? [{ title: 'Picked before', effects: before }, ...all] : all;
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
    if (isOpen) list.current?.focus();
  }, [isOpen]);

  const pick = (effect: string) => {
    onSet(effect);
    setOpen(false);
    store.set({ haptics: [effect, ...recent.filter((one) => one !== effect)].slice(0, RECENT) });
  };
  if (!isOpen) return <div><Button isSmall onClick={() => setOpen(true)}>{row.own === null ? 'Pick one' : 'Pick another'}</Button></div>;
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
        else if (event.key === 'Escape') setOpen(false);
        else return;
        event.preventDefault();
      }}
    >
      {groups.map(({ title, effects }, group) => (
        <div key={title}>
          {title && <h4>{title}</h4>}
          {effects.map(({ value, title: words }) => {
            const key = `${group} ${value}`;
            return (
              <button
                key={key} data-key={key} type="button" role="option" tabIndex={-1} aria-selected={value === row.own}
                className={names({ choice: true, on: value === row.own, at: key === at })}
                onPointerEnter={() => setAt(key)} onPointerLeave={() => setAt(null)} onClick={() => pick(value)}
              >
                <span className="words">{words}</span>
              </button>
            );
          })}
        </div>
      ))}
    </div>
  );
}
