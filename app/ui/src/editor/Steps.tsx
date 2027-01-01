// A macro's steps, one under the other: drag one to move it. Record adds what's pressed.

import { useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Text, names } from '../controls.tsx';
import type { Input, Row, Value } from '../types.ts';
import { KeyField } from './KeyField.tsx';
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

export function Steps({ input: { ways, steps }, own, onSet, onSetOne }: Props) {
  const { store, shell } = useHere();
  const { board } = useStore();
  const [isRecording, setRecording] = useState(false);
  const [dragged, setDragged] = useState<number | null>(null);
  /** with what was recorded and isn't back from the core yet */
  const latest = useRef(own);
  const last = useRef(Promise.resolve());
  if (!isRecording) latest.current = own;

  const stop = () => setRecording(false);
  useRecorder(isRecording, (key, held) => {
    last.current = last.current.then(async () => {
      try {
        const { name } = await shell.ask<{ name: string }>({ do: 'keycode', board: board!.id, key, held });
        latest.current = [...latest.current, { [ways[0]!.name]: name }];
        onSet(latest.current);
      } catch (why) {
        store.tell((why as Error).message);
      }
    });
  }, stop);

  const moveTo = (to: number) => {
    if (dragged === null || dragged === to) return;
    const all = [...own];
    all.splice(to, 0, all.splice(dragged, 1)[0]!);
    setDragged(to);
    onSet(all);
  };
  return (
    <>
      <ol className="steps" aria-label="Steps">
        {steps.map((step, i) => (
          <li
            key={i} className={names({ dragged: dragged === i })} onDragOver={(event) => {
              event.preventDefault();
              moveTo(i);
            }}
          >
            <span className="grip" title="Drag to move" draggable aria-hidden="true" onDragStart={() => setDragged(i)} onDragEnd={() => setDragged(null)}>⠿</span>
            <span className="what">{step.title}</span>
            <One row={step} onSet={(value, stroke) => onSetOne(step, value, stroke)} />
            <button type="button" className="star" title="Remove" aria-label="Remove" onClick={() => onSet(own.filter((_, at) => at !== i))}>✕</button>
            {step.warning && <p className="warning" role="alert">{step.warning}</p>}
          </li>
        ))}
        {!steps.length && !isRecording && <li className="note">Record the keys, or add steps one by one.</li>}
        {isRecording && <li className="note">Press keys. Each one is added. Esc to stop.</li>}
      </ol>
      <div className="chips">
        <Button className="record" isOn={isRecording} onClick={() => setRecording(!isRecording)}>{isRecording ? 'Stop' : 'Record keys'}</Button>
        {ways.map(({ name, title, now }) => <Button key={name} disabled={isRecording} onClick={() => onSet([...own, { [name]: now }])}>+ {title}</Button>)}
      </div>
    </>
  );
}

function One({ row, onSet }: { row: Row; onSet(value: Value, stroke?: string): void }) {
  const { input, now, title } = row;
  switch (input.type) {
    case 'keycode':
      return <KeyField row={row} title={title} onSet={onSet} />;
    case 'number':
      return (
        <label className="inline">
          <input
            className="field-text" type="number" aria-label={title} min={input.least} max={input.most} step={input.step} defaultValue={Number(now)} key={String(now)}
            onBlur={({ target }) => {
              const value = Math.round(Number(target.value));
              const fits = Math.max(input.least, Math.min(input.most, value));
              target.value = String(fits);
              if (fits !== now) onSet(fits);
            }}
          />
          {input.unit}
        </label>
      );
    default:
      return <Text value={String(now ?? '')} aria-label={title} placeholder="Text to type" onType={(text) => onSet(text, 'type')} />;
  }
}
