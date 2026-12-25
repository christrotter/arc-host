// The input for a keycode: a list to search, a key to press, or QMK's own way to write it.

import { useEffect, useMemo, useRef, useState } from 'react';

import { Button, Text, names } from '../controls.tsx';
import { useHere, useStore } from '../context.ts';
import type { Code, Row } from '../types.ts';
import { isCalled, search } from './search.ts';

interface Typed extends Code {
  note: string | null;
}

/** Where another keycode still has to go in a name, as in "LT(_NAV, …)". */
const HOLE = '…';
const HELD = { Meta: 'command', Shift: 'shift', Alt: 'option', Control: 'control' } as const;

export function KeycodeInput({ row, isPedals, onSet }: { row: Row; isPedals: boolean; onSet(value: string): void }) {
  const { store, shell } = useHere();
  const { about, board } = useStore();
  const [typed, setTyped] = useState('');
  const [at, setAt] = useState(0);
  const [isRecording, setRecording] = useState(false);
  /** one with a hole, which the next one that's picked goes in */
  const [around, setAround] = useState<Code | null>(null);
  const [written, setWritten] = useState<Typed | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  const groups = about && (isPedals ? about.pedalKeycodes : about.keycodes);
  const found = useMemo(() => {
    const all = search(groups ?? [], typed);
    // something with a hole can't go in another
    return around ? all.map(({ title, codes }) => ({ title, codes: codes.filter(({ name }) => !name.includes(HOLE)) })) : all;
  }, [groups, typed, around]);
  const isListed = found.some(({ codes }) => codes.some((code) => isCalled(code, typed.trim())));
  const mine = written && !isListed ? [{ title: '', codes: [written as Code] }] : [];
  const shown = [...mine, ...found].filter(({ codes }) => codes.length > 0);
  const flat = shown.flatMap(({ codes }) => codes);
  // two of the user's own can do the same, so what it does only counts if its name isn't here
  const isNamed = useMemo(() => !!groups?.some(({ codes }) => codes.some((code) => isCalled(code, row.own))), [groups, row.own]);
  const isOn = (code: Code) => (isNamed ? isCalled(code, row.own) : code.number !== undefined && code.number === row.number);

  // what's typed may be a keycode that's in no list, such as LGUI(LSFT(KC_4))
  useEffect(() => {
    setWritten(null);
    const text = typed.trim();
    if (!text || !board?.id) return;
    let isOver = false;
    shell.ask<Typed>({ do: 'keycode', board: board.id, text, pedals: isPedals }).then(
      (code) => !isOver && setWritten(code),
      () => {},
    );
    return () => {
      isOver = true;
    };
  }, [typed, board?.id, isPedals, shell]);

  useEffect(() => {
    list.current?.querySelector('.at')?.scrollIntoView({ block: 'nearest' });
  }, [at, shown.length]);

  const pick = (code: Code) => {
    setTyped('');
    setAt(0);
    if (code.name.includes(HOLE)) {
      setAround(code);
      field.current?.focus();
      return;
    }
    onSet(around ? around.name.replace(HOLE, code.name) : code.name);
    setAround(null);
  };

  useEffect(() => {
    if (!isRecording || !board?.id) return;
    let last = '';
    const record = (event: KeyboardEvent, key: string) => {
      const held = [event.ctrlKey && 'control', event.altKey && 'option', event.shiftKey && 'shift', event.metaKey && 'command'];
      setRecording(false);
      shell.ask<Typed>({ do: 'keycode', board: board.id, key, held: held.filter(Boolean), pedals: isPedals }).then(
        (code) => pick(code),
        (why: Error) => store.tell(why.message),
      );
    };
    // a modifier counts by itself once it's let go with nothing else pressed
    const down = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (event.key in HELD) last = event.code;
      else if (event.key === 'Escape' && !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey) setRecording(false);
      else record(event, event.code);
    };
    const up = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (event.code === last) record(event, event.code);
    };
    const stop = () => setRecording(false);
    window.addEventListener('keydown', down, true);
    window.addEventListener('keyup', up, true);
    window.addEventListener('blur', stop);
    return () => {
      window.removeEventListener('keydown', down, true);
      window.removeEventListener('keyup', up, true);
      window.removeEventListener('blur', stop);
    };
  });

  return (
    <>
      <div className="line-up">
        <Text
          field={field} value={typed} autoFocus placeholder={around ? 'Search for the other key' : 'Search keys, or type a keycode'}
          aria-label="Search keycodes"
          onType={(text) => {
            setTyped(text);
            setAt(0);
          }}
          onKeyDown={(event) => {
            const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
            if (step) setAt(Math.max(0, Math.min(flat.length - 1, at + step)));
            else if (event.key === 'Enter' && flat[at] && (typed || at > 0)) pick(flat[at]);
            else if (event.key === 'Escape' && (typed || around)) {
              setTyped('');
              setAround(null);
            } else return;
            event.preventDefault();
          }}
        />
        <Button isOn={isRecording} title="Press a key to use it. Esc stops" onClick={() => setRecording(!isRecording)}>
          {isRecording ? 'Press a key' : 'Record'}
        </Button>
      </div>
      {around && (
        <p className="note">
          {around.title}: now pick the other key
          <Button isSmall onClick={() => setAround(null)}>Cancel</Button>
        </p>
      )}
      <div className="choices" ref={list} role="listbox" aria-label="Keycodes">
        {shown.map(({ title, codes }, i) => (
          <div key={`${title}${i}`}>
            {title && <h4>{title}</h4>}
            {codes.map((code) => (
              <button
                key={code.name} type="button" role="option" aria-selected={isOn(code)} tabIndex={-1}
                className={names({ choice: true, on: isOn(code), at: flat[at] === code && (typed !== '' || at > 0) })}
                onClick={() => pick(code)}
              >
                <span className="cap">{code.cap || '–'}</span>
                <span className="words">{code.title}</span>
                <span className="code">{code.name}</span>
              </button>
            ))}
          </div>
        ))}
        {groups && shown.length === 0 && <p className="none">There’s no such keycode.</p>}
      </div>
    </>
  );
}
