// The menu to make a keycode, or to change one. Nothing counts until its button is pressed: Esc, ✕ and Cancel drop it.

import { useEffect } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Text } from '../controls.tsx';
import type { Input, Row, Value } from '../types.ts';
import { alone } from '../words.ts';
import { InputView } from './Fields.tsx';
import { KeyField } from './KeyField.tsx';
import { Steps } from './Steps.tsx';

/** `onGive` puts it on the key that it's for. Without one it's open by itself. */
export function KeycodeMenu({ onGive }: { onGive?(name: string): void }) {
  const { store } = useHere();
  const { making, page, wrong } = useStore();
  const made = making && page?.keycode?.name === making.name ? page!.keycode : null;
  useEffect(() => {
    // before the editor's own, which would close all of it
    const pressed = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || document.querySelector('.popover, .making .record.on')) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      store.dropKeycode();
    };
    window.addEventListener('keydown', pressed, true);
    return () => window.removeEventListener('keydown', pressed, true);
  }, [store]);
  if (!making || !made) return null;

  const { isNew, isNamed, why } = making;
  const { editor: { sections, uses, remove, words }, suggested, isOwn, name } = made;
  const field = sections[0]!.tabs[0]!.fields[0]!;
  const keys = uses.filter(({ at }) => at.layer).length;
  const set = (row: Row, now: Value, stroke?: string) =>
    store.edit({ do: 'set', at: field.at, path: row.path, now }, stroke && `${row.path} ${stroke}`);
  /** it still needs a key */
  const isUnset = field.rows.some(({ input, clear, number }) => input.type === 'keycode' && clear === null && !number);
  const isWrong = wrong?.at === JSON.stringify(field.at);
  const title = isNew ? 'New keycode' : 'Edit keycode';
  return (
    <div className="making" role="dialog" aria-label={title}>
      <header>
        <h2>{title}{!isOwn && <small>{name}: {words}</small>}</h2>
        <Button look="plain" aria-label="Close" title="Cancel (Esc)" onClick={store.dropKeycode}>✕</Button>
      </header>
      {field.rows.map((row) => (
        <div key={row.path.join() || 'name'} className="row" data-row={row.path.at(-1) ?? 'name'}>
          <span className="what">{row.title}</span>
          {row.input.type === 'name' ? (
            <Text
              value={isNew && !isNamed ? '' : name} placeholder={suggested} aria-label={row.title} isWrong={!!why} autoFocus
              onDone={(text) => void store.nameKeycode(text.toUpperCase())}
            />
          ) : <One row={row} onSet={(now, stroke) => set(row, now, stroke)} onSetOne={set} />}
          {row.input.type === 'name' && why && <p className="bad">{alone(why)}</p>}
          {row.warning && <p className="warning" role="alert">{row.warning}</p>}
          {row.note && <p className="note">{row.note}</p>}
        </div>
      ))}
      {isWrong && <p className="bad">{alone(wrong.why)}</p>}
      {!isNew && field.problem && !isWrong && <p className="bad">{alone(field.problem)}</p>}
      {keys > 1 && <p className="note" title={uses.map((use) => use.title).join('\n')}>On {keys} keys. A change here changes them all.</p>}
      <div className="ends">
        {!isNew && remove && (
          <Button look="danger" disabled={!!remove.cannot} title={remove.cannot ?? remove.title} onClick={() => void store.deleteKeycode()}>Delete</Button>
        )}
        <span className="grow" />
        <Button look="plain" onClick={store.dropKeycode}>Cancel</Button>
        <Button
          look="main-one" disabled={!!field.problem || !!why || isUnset} title={field.problem ? alone(field.problem) : undefined}
          onClick={() => void store.keepKeycode(isNew ? onGive : undefined)}
        >
          {isNew ? 'Add to this key' : 'Save'}
        </Button>
      </div>
    </div>
  );
}

interface OneProps {
  row: Row;
  onSet(value: Value, stroke?: string): void;
  onSetOne(row: Row, value: Value, stroke?: string): void;
}

function One({ row, onSet, onSetOne }: OneProps) {
  const { input, own, title, words, clear } = row;
  const clearing = clear !== null && own !== null && input.type !== 'led' && input.type !== 'text' && (
    <button type="button" className="star" title={`Clear setting (${clear})`} aria-label="Clear setting" onClick={() => onSet(null)}>✕</button>
  );
  switch (input.type) {
    case 'keycode':
      return <div className="inline"><KeyField row={row} title={title} onSet={onSet} />{clearing}</div>;
    case 'steps':
      return <div className="does"><Steps input={input} own={(own as Record<string, Value>[] | null) ?? []} onSet={onSet} onSetOne={onSetOne} /></div>;
    case 'choice':
      // what it's set to for the whole keyboard shows through here
      return clear !== null ? <div className="inline"><InputView row={row} title={title} onSet={onSet} />{clearing}</div> : <Select input={input} row={row} onSet={onSet} />;
    case 'number':
      return <div className="inline"><InputView row={row} title={title} onSet={onSet} /><span>{words}</span>{clearing}</div>;
    case 'text':
      return <Text value={String(own ?? '')} aria-label={title} placeholder={String(row.now ?? 'Optional')} onType={(text) => onSet(text || null, 'type')} />;
    default:
      return <div className="does"><InputView row={row} title={title} onSet={onSet} /></div>;
  }
}

function Select({ input, row, onSet }: { input: Input & { type: 'choice' | 'choices' }; row: Row; onSet(value: Value): void }) {
  const at = input.options.findIndex(({ value }) => JSON.stringify(value) === JSON.stringify(row.now));
  return (
    <select className="field-text" aria-label={row.title} value={at} onChange={({ target }) => onSet(input.options[Number(target.value)]!.value)}>
      {at < 0 && <option value={-1}>{row.words}</option>}
      {input.options.map(({ title }, i) => <option key={title} value={i}>{title}</option>)}
    </select>
  );
}
