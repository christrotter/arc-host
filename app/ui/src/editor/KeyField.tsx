// One key in a keycode: type to search for it, or record it.

import { useState } from 'react';

import { Button, Text } from '../controls.tsx';
import { useHere, useStore } from '../context.ts';
import type { Code, Row } from '../types.ts';
import { Option, type Typed, useWritten } from './Keycode.tsx';
import { useRecorder } from './record.ts';
import { isCalled, search } from './search.ts';

/** Fewer than in a key's own list, as they're over what's under the field. */
const MOST = 6;

export function KeyField({ row, title, onSet }: { row: Row; title: string; onSet(value: string): void }) {
  const { store, shell } = useHere();
  const { about, board } = useStore();
  /** null while the field has what's set */
  const [typed, setTyped] = useState<string | null>(null);
  const [at, setAt] = useState(0);
  const [isRecording, setRecording] = useState(false);
  const written = useWritten(typed ?? '', false);
  // one that still needs another has no place in here
  const groups = about?.keycodes.map((group) => ({ ...group, codes: group.codes.filter(({ name }) => !name.includes('…')) })) ?? [];
  const { codes } = typed?.trim() ? search(groups, typed) : { codes: [] };
  const isListed = codes.some((code) => isCalled(code, typed?.trim()));
  const shown = (written && !isListed ? [written as Code, ...codes] : codes).slice(0, MOST);
  const pick = (code: Code) => {
    setTyped(null);
    setAt(0);
    onSet(code.name);
  };
  useRecorder(isRecording, (key, held) => {
    setRecording(false);
    shell.ask<Typed>({ do: 'keycode', board: board!.id, key, held }).then(pick, (why: Error) => store.tell(why.message));
  }, () => setRecording(false));
  const isSet = row.now !== null && row.number !== 0;
  return (
    <span className="inline key-field" onBlur={(event) => !event.currentTarget.contains(event.relatedTarget) && setTyped(null)}>
      <Text
        value={isRecording ? '' : (typed ?? (isSet ? row.words : ''))} aria-label={title} placeholder={isRecording ? 'Press a key...' : 'Type or record a key'}
        onFocus={({ target }) => target.select()}
        onType={(text) => {
          setTyped(text);
          setAt(0);
        }}
        onKeyDown={(event) => {
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (step && shown.length > 0) setAt(Math.max(0, Math.min(shown.length - 1, at + step)));
          else if (event.key === 'Enter' && typed && shown[at]) pick(shown[at]);
          else return;
          event.preventDefault();
        }}
      />
      <Button className="record" isOn={isRecording} title={isRecording ? 'Esc to cancel' : 'Record'} aria-label="Record" onClick={() => setRecording(!isRecording)} />
      {!!typed?.trim() && (
        <div className="choices" role="listbox" aria-label={title} onPointerDown={(event) => event.preventDefault()}>
          {shown.map((code, i) => <Option key={code.name} code={code} isOn={false} isAt={i === at} onPick={() => pick(code)} />)}
          {shown.length === 0 && <p className="none">No match.</p>}
        </div>
      )}
    </span>
  );
}
