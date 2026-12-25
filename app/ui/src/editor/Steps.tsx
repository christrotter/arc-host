// A macro's steps: each opens to be changed, and Record adds what's pressed.

import { useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import type { Input, Row, Value, Way } from '../types.ts';
import { InputView, Notes } from './Fields.tsx';
import { useRecorder } from './record.ts';

type Step = Record<string, Value>;

interface Props {
  input: Input & { type: 'steps' };
  own: Step[];
  /** all of them */
  onSet(steps: Step[], stroke?: string): void;
  /** what one of them has */
  onSetOne(row: Row, value: Value, stroke?: string): void;
}

export function StepsInput({ input: { ways, steps }, own, onSet, onSetOne }: Props) {
  const { store, shell } = useHere();
  const { board } = useStore();
  const [open, setOpen] = useState<number | null>(null);
  const [isRecording, setRecording] = useState(false);
  /** with what was recorded and isn't back from the core yet */
  const latest = useRef(own);
  const last = useRef(Promise.resolve());
  if (!isRecording) latest.current = own;

  const stop = () => {
    setRecording(false);
    // what's on its way still belongs to it
    void last.current.then(store.endStroke);
  };
  useRecorder(isRecording, (key, held) => {
    last.current = last.current.then(async () => {
      try {
        const { name } = await shell.ask<{ name: string }>({ do: 'keycode', board: board!.id, key, held });
        latest.current = [...latest.current, { [ways[0]!.name]: name }];
        onSet(latest.current, 'record');
      } catch (why) {
        store.tell((why as Error).message);
      }
    });
  }, stop);

  const add = ({ name, now }: Way) => {
    onSet([...own, { [name]: now }]);
    setOpen(own.length);
  };
  const move = (from: number, to: number) => {
    const all = own.filter((_, i) => i !== from);
    all.splice(to, 0, own[from]!);
    onSet(all);
    setOpen(null);
  };
  return (
    <>
      <ol className="steps">
        {steps.map((step, i) => (
          <li key={i} className={names({ row: true, open: i === open })}>
            <div className="said">
              <span className="what">{step.title}</span>
              <b className="words">{step.words}</b>
              <span className="grow" />
              <Button look="plain" isSmall disabled={i === 0} title="Earlier" aria-label="Earlier" onClick={() => move(i, i - 1)}>↑</Button>
              <Button look="plain" isSmall disabled={i === steps.length - 1} title="Later" aria-label="Later" onClick={() => move(i, i + 1)}>↓</Button>
              <Button look="plain" isSmall isOn={i === open} onClick={() => setOpen(i === open ? null : i)}>Change</Button>
              <Button
                look="plain" isSmall
                onClick={() => {
                  onSet(own.filter((_, at) => at !== i));
                  setOpen(null);
                }}
              >
                Remove
              </Button>
            </div>
            {i === open && (
              <InputView
                row={step} title={step.title}
                onSet={(value, stroke) => {
                  onSetOne(step, value, stroke);
                  if (step.input.type === 'keycode') setOpen(null);
                }}
              />
            )}
            <Notes row={step} onSet={(value) => onSetOne(step, value)} />
          </li>
        ))}
      </ol>
      <div className="chips">
        <span className="note">Add</span>
        {ways.map((way) => <Button key={way.name} isSmall disabled={isRecording} onClick={() => add(way)}>{way.title}</Button>)}
        <Button isSmall isOn={isRecording} title="Each key that you press is added, with its modifiers. Esc stops" onClick={() => (isRecording ? stop() : setRecording(true))}>
          {isRecording ? 'Press keys. Esc stops' : 'Record'}
        </Button>
      </div>
    </>
  );
}
