// What's open: a part, a trackball or the layer. The core says which fields there are, and this draws an input for each.

import { useState } from 'react';

import { Matches } from '../apps/Matches.tsx';
import { useHere, useStore } from '../context.ts';
import { Button, Popover, Segments, Text, names } from '../controls.tsx';
import type { Editor as Shown, Field, Match, Open, Row, Tab, Value } from '../types.ts';
import { AnimationInput } from './Animation.tsx';
import { ColourInput } from './Colour.tsx';
import { HapticInput } from './Haptic.tsx';
import { KeycodeInput } from './Keycode.tsx';

interface Props {
  editor: Shown;
  open: Open;
  anchor: DOMRect;
  /** what the part does, in a line */
  words: string | null;
  onTurn(turn: number): void;
  onClose(): void;
}

export function Editor({ editor, open, anchor, words, onTurn, onClose }: Props) {
  const { store } = useHere();
  const { page } = useStore();
  const layer = page?.layers.find(({ name }) => name === page.layer);
  return (
    <Popover anchor={anchor} title={editor.title} spares="[data-part], .foot" onClose={onClose}>
      <header>
        <h1>
          {editor.title}
          <small>{open === 'layer' ? 'The layer itself' : `On ${page?.title}${words ? `: ${words}` : ''}`}</small>
        </h1>
        <Button
          look="danger" isSmall disabled={!editor.reset} title="Puts all of it back as it was made"
          onClick={() => editor.reset && store.edit(editor.reset)}
        >
          Reset
        </Button>
      </header>
      <div className="body">
        {editor.sections.map(({ title, tabs }, i) => (
          <Section key={title + i} title={title} tabs={tabs} onTab={title === 'Leds' ? onTurn : undefined} />
        ))}
        {open === 'layer' && layer?.matches && (
          <div className="section">
            <Button
              look="danger" isSmall
              onClick={() => {
                store.edit({ do: 'remove', name: layer.name });
                onClose();
              }}
            >
              Remove this layer
            </Button>
          </div>
        )}
      </div>
    </Popover>
  );
}

function Section({ title, tabs, onTab }: { title: string; tabs: Tab[]; onTab?: ((tab: number) => void) | undefined }) {
  const [on, setOn] = useState(0);
  const tab = tabs[on] ?? tabs[0]!;
  const isChanged = tabs.map(({ fields }) => fields.some((field) => field.isChanged));
  return (
    <section className="section">
      {title && <h2>{title}</h2>}
      {tabs.length > 1 && (
        <Segments
          isTabs label={title} on={on} options={tabs.map((one, i) => ({ value: i, title: isChanged[i] ? `${one.title} ◆` : one.title }))}
          onPick={(value) => {
            setOn(value);
            onTab?.(value);
          }}
        />
      )}
      {tab.fields.map((field, i) => (
        <FieldView key={JSON.stringify(field.at)} field={field} isSaidNext={field.cannot === (tab.fields[i + 1]?.cannot ?? '')} />
      ))}
    </section>
  );
}

/** `isSaidNext`: the field after it says the same about why it can't be changed. */
function FieldView({ field, isSaidNext }: { field: Field; isSaidNext: boolean }) {
  const { store } = useHere();
  const { wrong } = useStore();
  const { at, title, rows, cannot, problem, isEdited } = field;
  const isOne = rows.length === 1 && !rows[0]!.title;
  const set = (row: Row, now: Value, stroke?: string) => {
    if (row.input.type === 'name') store.edit({ do: 'rename', name: at.layer, to: now });
    else store.edit({ do: 'set', at, path: row.path, now }, stroke && `${JSON.stringify(at)} ${row.path} ${stroke}`);
  };
  return (
    <div className="field">
      {!isOne && title && <h3 className={names({ edited: isEdited })}>{title}</h3>}
      {rows.map((row) => (
        <RowView
          key={row.path.join()} row={row} title={isOne ? title : row.title} isEdited={isOne && isEdited} isFixed={!!cannot}
          onSet={(now, stroke) => set(row, now, stroke)}
        />
      ))}
      {cannot && !isSaidNext && <p className="note">{cannot}</p>}
      {problem && <p className="bad">{problem}</p>}
      {wrong?.at === JSON.stringify(at) && <p className="bad">{wrong.why}</p>}
    </div>
  );
}

interface RowProps {
  row: Row;
  title: string;
  isEdited: boolean;
  isFixed: boolean;
  onSet(value: Value, stroke?: string): void;
}

/** What counts and where it's from, then the input. */
function RowView({ row, title, isEdited, isFixed, onSet }: RowProps) {
  const { input, own, words, from, note, instead } = row;
  const isText = ['text', 'address', 'name', 'matches'].includes(input.type);
  const canClear = own !== null && !isFixed && !['name', 'matches', 'fixed'].includes(input.type);
  return (
    <div className="row">
      <div className="said">
        <span className={names({ what: true, edited: isEdited })}>{title}</span>
        {!isText && <b className={names({ words: true, below: own === null })}>{words}</b>}
        {from && <span className="from">from {from}</span>}
        {canClear && <Button look="plain" isSmall title="Leave it to the layer below" onClick={() => onSet(null)}>Clear</Button>}
      </div>
      {!isFixed && <InputView row={row} title={title} onSet={onSet} />}
      {note && (
        <p className="note">
          {note}
          {instead && <Button isSmall onClick={() => onSet(instead.value)}>{instead.title}</Button>}
        </p>
      )}
    </div>
  );
}

function InputView({ row, title, onSet }: { row: Row; title: string; onSet(value: Value, stroke?: string): void }) {
  const { store, shell } = useHere();
  const { input, own, now } = row;
  switch (input.type) {
    case 'keycode':
      return <KeycodeInput row={row} isPedals={input.pedals} onSet={onSet} />;
    case 'led':
      return <ColourInput row={row} led={input} onSet={onSet} />;
    case 'colour':
      return <ColourInput row={row} led={null} onSet={onSet} />;
    case 'haptic':
      return <HapticInput row={row} half={input.half} onSet={onSet} />;
    case 'choice':
      return <div><Segments label={title} options={input.options} on={own} below={now} onPick={(value) => onSet(value)} /></div>;
    case 'choices': {
      const on = Array.isArray(now) ? (now as Value[]) : [];
      const turn = (value: Value) => (on.includes(value) ? on.filter((one) => one !== value) : [...on, value]);
      return (
        <div className="line-up">
          {input.options.map(({ value, title: words }) => (
            <label key={words}>
              <input type="checkbox" checked={on.includes(value)} onChange={() => turn(value).length > 0 && onSet(turn(value))} /> {words}
            </label>
          ))}
        </div>
      );
    }
    case 'animation':
      return <AnimationInput row={row} title={title} onSet={onSet} />;
    case 'number': {
      const { least, most, step } = input;
      const value = typeof now === 'number' ? now : least;
      return (
        <input
          type="range" aria-label={title} min={least} max={most} step={step} value={value}
          className={names({ below: own === null, unset: now === null })}
          onChange={({ target }) => onSet(Number(target.value), 'slide')} onPointerUp={store.endStroke} onBlur={store.endStroke}
        />
      );
    }
    case 'text':
      return (
        <Text
          value={String(own ?? '')} aria-label={title} placeholder={now === null ? '' : String(now)}
          onType={(text) => onSet(text || null, 'type')} onBlurCapture={store.endStroke}
        />
      );
    case 'name':
      return <Text value={String(own ?? '')} aria-label={title} onDone={(text) => text.trim() && onSet(text.trim())} />;
    case 'address':
      return (
        <div className="line-up">
          <Text value={String(own ?? '')} aria-label={title} placeholder="https://…" onDone={(text) => onSet(text.trim() || null)} />
          <Button isSmall disabled={!own} onClick={() => void shell.browse(String(own))}>Open</Button>
        </div>
      );
    case 'matches':
      return <Matches matches={(own as Match[] | null) ?? []} onSet={onSet} />;
    case 'fixed':
      return null;
  }
}
