// The input for a keycode: a short list to search, a key to press, or QMK's own way to write it. The menu to make one or to
// change one takes the list's place.

import { createContext, useContext, useEffect, useId, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import { Button, Text, names } from '../controls.tsx';
import { useHere, useStore } from '../context.ts';
import type { Code, Row } from '../types.ts';
import { KeycodeMenu } from './Menu.tsx';
import { useRecorder } from './record.ts';
import { isCalled, search } from './search.ts';

export interface Typed extends Code {
  note: string | null;
}

/** Where another keycode still has to go in a name, as in "LT(_NAV, …)". */
const HOLE = '…';

const Spot = createContext<HTMLElement | null>(null);
/** Where a key's tap and hold are shown, for an editor that has a place for them. */
export const TapSpot = Spot.Provider;

/** What's typed may be a keycode that's in no list, such as LGUI(LSFT(KC_4)). */
export function useWritten(typed: string, isPedals: boolean): Typed | null {
  const { shell } = useHere();
  const { board } = useStore();
  const [written, setWritten] = useState<Typed | null>(null);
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
  return written;
}

const bare = (text: string) => text.replaceAll(' ', '');

/** A keycode that does one thing tapped and another held, as those two. */
function halvesOf(name: unknown, codes: Code[]): { hold: Code; tap: string } | null {
  if (typeof name !== 'string') return null;
  for (const hold of codes) {
    if (!hold.hold) continue;
    const [before, after] = bare(hold.name).split(HOLE) as [string, string];
    const text = bare(name);
    if (text.startsWith(before) && text.endsWith(after)) return { hold, tap: text.slice(before.length, text.length - after.length) };
  }
  return null;
}

export function KeycodeInput({ row, isPedals, onSet }: { row: Row; isPedals: boolean; onSet(value: string): void }) {
  const { store, shell } = useHere();
  const { about, board, making } = useStore();
  const host = useId();
  const [typed, setTyped] = useState('');
  const [at, setAt] = useState(0);
  const [isRecording, setRecording] = useState(false);
  /** one with a hole, which the next one that's picked goes in */
  const [around, setAround] = useState<Code | null>(null);
  const written = useWritten(typed, isPedals);
  const spot = useContext(Spot);
  const [side, setOnly] = useState<'tap' | 'hold'>('tap');
  const setSide = (now: 'tap' | 'hold') => {
    setOnly(now);
    setTyped('');
    setAround(null);
    setAt(0);
  };
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  const groups = about && (isPedals ? about.pedalKeycodes : about.keycodes);
  const every = useMemo(() => (groups ?? []).flatMap(({ codes }) => codes), [groups]);
  const halves = useMemo(() => (spot ? halvesOf(row.now, every) : null), [spot, row.now, every]);
  /** what the list is about */
  const called = !spot ? row.own : side === 'hold' ? halves?.hold.name : row.own === null ? null : (halves?.tap ?? row.own);
  const found = useMemo(() => {
    if (spot && side === 'hold') {
      return search([{ title: '', codes: every.filter(({ hold }) => hold) }], typed);
    }
    // something with a hole can't go in another
    const fitting = around && groups?.map(({ title, codes }) => ({ title, codes: codes.filter(({ name }) => !name.includes(HOLE)) }));
    return search(fitting ?? groups ?? [], typed);
  }, [groups, every, typed, around, spot, side]);
  const isListed = found.codes.some((code) => isCalled(code, typed.trim()));
  const shown = written && !isListed ? [written as Code, ...found.codes] : found.codes;
  // two of the user's own can do the same, so what it does only counts if its name isn't here
  const isNamed = useMemo(() => !!groups?.some(({ codes }) => codes.some((code) => isCalled(code, called))), [groups, called]);
  const isOn = (code: Code) => (isNamed ? isCalled(code, called) : !halves && code.number !== undefined && code.number === row.number);

  useEffect(() => {
    list.current?.querySelector('.at')?.scrollIntoView({ block: 'nearest' });
  }, [at, shown.length]);

  // whoever closes the editor has dropped it
  useEffect(() => () => void (store.get().making?.host === host && store.dropKeycode()), [store, host]);

  const pick = (code: Code) => {
    setTyped('');
    setAt(0);
    // a hold goes round the tap that's there
    const tap = halves?.tap ?? (typeof row.now === 'string' && row.now ? row.now : null);
    if (spot && code.hold && side === 'hold' && tap) return onSet(code.name.replace(HOLE, tap));
    if (code.name.includes(HOLE)) {
      setAround(code);
      field.current?.focus();
      return;
    }
    const outer = around ?? (spot && side === 'tap' ? halves?.hold : null);
    onSet(outer ? outer.name.replace(HOLE, code.name) : code.name);
    setAround(null);
  };

  useRecorder(isRecording, (key, held) => {
    setRecording(false);
    shell.ask<Typed>({ do: 'keycode', board: board!.id, key, held, pedals: isPedals }).then(
      (code) => pick(code),
      (why: Error) => store.tell(why.message),
    );
  }, () => setRecording(false));

  const record = (
    <Button className="record" isOn={isRecording} title="Esc to cancel" onClick={() => setRecording(!isRecording)}>
      {isRecording ? 'Press a key...' : 'Record'}
    </Button>
  );
  /** pedals only have QMK's, and a hold isn't a keycode by itself */
  const canMake = !isPedals && !around && !(spot && side === 'hold');
  const own = halves ? null : row.own !== null ? row.named : null;
  /** the user's own say themselves what they do while they're held */
  const hasHold = !!halves || row.now === null || row.canHold;
  const tapCap = halves ? (every.find((code) => bare(code.name) === halves.tap || isCalled(code, halves.tap))?.cap ?? halves.tap) : row.cap;
  return (
    <>
      {spot && createPortal(
        <>
          <button type="button" className={names({ on: side === 'tap' })} aria-pressed={side === 'tap'} onClick={() => setSide('tap')}>
            <small>{halves ? 'Tap' : 'Key'}</small><b>{tapCap || 'None'}</b>
          </button>
          {hasHold && <i />}
          {hasHold && <button type="button" className={names({ on: side === 'hold', unset: !halves })} aria-pressed={side === 'hold'} onClick={() => setSide('hold')}>
            <small>Hold</small><b>{halves?.hold.hold ?? '+'}</b>
          </button>}
          {side === 'hold' && halves && <Button isSmall onClick={() => onSet(halves.tap)}>Remove hold</Button>}
          {record}
        </>, spot,
      )}
      {making?.host === host && <KeycodeMenu onGive={onSet} />}
      {making?.host !== host && <div className="line-up">
        <Text
          field={field} value={typed} autoFocus placeholder={around ? 'Search for the tap key' : 'Search or type a keycode'}
          aria-label="Search keycodes"
          onType={(text) => {
            setTyped(text);
            setAt(0);
          }}
          onKeyDown={(event) => {
            const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
            if (step) setAt(Math.max(0, Math.min(shown.length - 1, at + step)));
            else if (event.key === 'Enter' && shown[at] && (typed || at > 0)) pick(shown[at]);
            else if (event.key === 'Escape' && (typed || around)) {
              setTyped('');
              setAround(null);
            } else return;
            event.preventDefault();
          }}
        />
        {!spot && record}
      </div>}
      {around && (
        <p className="note">
          {around.title}: now pick {around.hold ? 'the tap key' : 'the key'}.
          <Button isSmall onClick={() => setAround(null)}>Cancel</Button>
        </p>
      )}
      {making?.host !== host && (
        <>
          <div className="choices" ref={list} role="listbox" aria-label="Keycodes">
            {shown.map((code, i) => <Option key={code.name} code={code} isOn={isOn(code)} isAt={i === at && (typed !== '' || at > 0)} onPick={() => pick(code)} />)}
            {groups && shown.length === 0 && <p className="none">No match.</p>}
          </div>
          <div className="ends">
            <span className="note">{found.more > 0 && `${found.more} more. ${typed ? 'Keep typing' : 'Search'} to find them.`}</span>
            {canMake && own && <Button onClick={() => store.openKeycode(own, host)}>Edit keycode</Button>}
            {canMake && <Button onClick={() => void store.newKeycode(host, shown.length === 0 ? typed : '').then(() => setTyped(''))}>New keycode</Button>}
          </div>
        </>
      )}
    </>
  );
}

export function Option({ code, isOn, isAt, onPick }: { code: Code; isOn: boolean; isAt: boolean; onPick(): void }) {
  return (
    <button type="button" role="option" aria-selected={isOn} tabIndex={-1} className={names({ choice: true, on: isOn, at: isAt })} onClick={onPick}>
      <span className="cap">{code.cap || '–'}</span>
      <span className="words">{code.title}</span>
      <span className="code">{code.name}</span>
    </button>
  );
}
