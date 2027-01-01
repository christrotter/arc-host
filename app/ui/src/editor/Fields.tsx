// What can be set on something: the core says which fields and rows there are, and this draws an input for each.

import { useEffect, useRef, useState } from 'react';

import { Matches } from '../apps/Matches.tsx';
import { useHere, useStore } from '../context.ts';
import { Button, Chips, Lines, Segments, Text, names } from '../controls.tsx';
import type { Editor, Field, Match, Row, Tab, Value } from '../types.ts';
import { alone } from '../words.ts';
import { AnimationInput } from './Animation.tsx';
import { ColourInput } from './Colour.tsx';
import { HapticInput } from './Haptic.tsx';
import { KeycodeInput } from './Keycode.tsx';
import { ModsInput } from './Mods.tsx';
import { WledInput } from './Wled.tsx';

/** More of them than this don't fit in a line. */
const MOST_SEGMENTS = 4;
/** And more than this fill the page, so they're a list. */
const MOST_CHIPS = 12;
/** How long a value has to rest before the keyboard plays an effect with it, in ms. */
const REST = 200;

export function Reset({ editor: { reset } }: { editor: Editor }) {
  const { store } = useHere();
  return (
    <Button
      look="danger" isSmall disabled={!reset}
      onClick={() => reset && store.edit(reset)}
    >
      Reset to default
    </Button>
  );
}

export function Sections({ editor: { sections }, ...more }: { editor: Pick<Editor, 'sections'> } & More) {
  return sections.map(({ title, tabs }, i) => <Section key={title + i} title={title} tabs={tabs} {...more} />);
}

interface More {
  /** whether a list of keycodes is closed until its keycode is to be changed */
  isFolded?: boolean;
  /** which rows are shown, if some of them are somewhere else */
  only?(row: Row): boolean;
  /** the lists of haptics are there without a click */
  isOpen?: boolean;
}

/** The way to take all of it away, for what can go. */
export function Remove({ editor: { remove }, onDone }: { editor: Editor; onDone?(): void }) {
  const { store } = useHere();
  if (!remove) return null;
  return (
    <section className="section">
      <Button
        look="danger" isSmall disabled={!!remove.cannot}
        onClick={() => {
          store.edit(remove.edit);
          onDone?.();
        }}
      >
        {remove.title}
      </Button>
      {remove.cannot && <p className="note">{remove.cannot}</p>}
    </section>
  );
}

function Section({ title, tabs, ...more }: { title: string; tabs: Tab[] } & More) {
  const [on, setOn] = useState(0);
  const tab = tabs[on] ?? tabs[0]!;
  const isChanged = tabs.map(({ fields }) => fields.some((field) => field.isChanged));
  return (
    <section className="section">
      {title && <h2>{title}</h2>}
      {tabs.length > 1 && (
        <Segments
          isTabs label={title} on={on} options={tabs.map((one, i) => ({ value: i, title: isChanged[i] ? `${one.title} ◆` : one.title }))}
          onPick={setOn}
        />
      )}
      {tab.fields.map((field, i) => (
        <FieldView key={JSON.stringify(field.at)} field={field} isSaidNext={field.cannot === (tab.fields[i + 1]?.cannot ?? '')} {...more} />
      ))}
    </section>
  );
}

/**
 * Lets the user feel each change that they make to a field, once it rests. It gives what to call with one. Other changes
 * aren't played: new firmware, a save or another computer can bring them.
 */
function useFeel(feel: Value) {
  const { store, shell } = useHere();
  const { board } = useStore();
  const now = JSON.stringify(feel);
  const last = useRef(now);
  const isTheirs = useRef(false);
  useEffect(() => {
    if (last.current === now) return;
    if (!isTheirs.current) {
      last.current = now;
      return;
    }
    const rest = setTimeout(() => {
      last.current = now;
      isTheirs.current = false;
      if (feel !== null && board?.id && store.isThere()) shell.ask({ do: 'play', board: board.id, motor: feel }).catch(() => {});
    }, REST);
    return () => clearTimeout(rest);
  }, [now]);
  return () => void (isTheirs.current = true);
}

/** `isSaidNext`: the field after it says the same about why it can't be changed. */
function FieldView({ field, isSaidNext, isFolded: isEach = false, only, isOpen }: { field: Field; isSaidNext: boolean } & More) {
  const { store } = useHere();
  const { wrong } = useStore();
  const { at, title, rows, cannot, problem, isEdited } = field;
  /** the row whose list is open, where there are a few of them */
  const [open, setOpen] = useState<string | null>(null);
  const isOne = rows.length === 1 && !rows[0]!.title;
  const onEdit = useFeel(field.feel);
  const isFolded = isEach || rows.filter(({ input }) => input.type === 'keycode').length > 1;
  const set = (row: Row, now: Value, stroke?: string) => {
    onEdit();
    store.edit({ do: 'set', at, path: row.path, now }, stroke && `${JSON.stringify(at)} ${row.path} ${stroke}`);
  };
  const isWrong = wrong?.at === JSON.stringify(at);
  const bad = (problem || isWrong) && <p className="bad">{alone(isWrong ? wrong.why : problem!)}</p>;
  return (
    <div className="field">
      {!isOne && title && <h3 className={names({ edited: isEdited })}>{title}</h3>}
      {!isOne && bad}
      {(only ? rows.filter(only) : rows).map((row) => {
        const name = row.path.join();
        const fold = { isOpen: open === name, onTurn: () => setOpen(open === name ? null : name) };
        return (
          <RowView
            key={name} row={row} title={isOne ? title : row.title} isEdited={isOne && isEdited} isFixed={!!cannot} isWrong={isWrong}
            hasList={isOpen} {...(isFolded && row.input.type === 'keycode' && { fold })}
            onSet={(now, stroke) => {
              set(row, now, stroke);
              setOpen(null);
            }}
          />
        );
      })}
      {cannot && !isSaidNext && <p className="note">{cannot}</p>}
      {isOne && bad}
    </div>
  );
}

interface RowProps {
  row: Row;
  title: string;
  isEdited: boolean;
  isFixed: boolean;
  /** it can't be what was typed last */
  isWrong?: boolean;
  /** for one that's closed until it's to be changed */
  fold?: { isOpen: boolean; onTurn(): void };
  /** its list is there without a click */
  hasList?: boolean;
  onSet(value: Value, stroke?: string): void;
}

/** What counts and where it's from, then the input. */
function RowView({ row, title, isEdited, isFixed, isWrong, fold, hasList, onSet }: RowProps) {
  const { input, own, words, from, clear } = row;
  const isText = ['text', 'lines', 'address', 'wled', 'name', 'matches'].includes(input.type);
  // picking what it would be anyway takes the setting away
  const isPlain = typeof row.otherwise === 'boolean';
  return (
    <div className="row" data-row={row.path.at(-1)}>
      <div className="said">
        <span className={names({ what: true, edited: isEdited })}>{title}</span>
        {!isText && <b className={names({ words: true, below: own === null })}>{words}</b>}
        {from && !hasList && <span className="from">from {from}</span>}
        <span className="grow" />
        {clear !== null && !isFixed && !isPlain && (
          <Button isSmall title={clear} onClick={() => onSet(null)}>Clear setting</Button>
        )}
        {fold && <Button isSmall isOn={fold.isOpen} data-fold="" aria-expanded={fold.isOpen} onClick={fold.onTurn}>Change</Button>}
      </div>
      {!isFixed && (!fold || fold.isOpen) && <InputView row={row} title={title} isWrong={isWrong} hasList={hasList} onSet={onSet} />}
      <Notes row={row} onSet={onSet} />
    </div>
  );
}

export function Notes({ row: { note, warning, instead }, onSet }: { row: Row; onSet(value: Value): void }) {
  return (
    <>
      {warning && <p className="warning" role="alert">{warning}</p>}
      {note && (
        <p className="note">
          {note}
          {instead && <Button isSmall onClick={() => onSet(instead.value)}>{instead.title}</Button>}
        </p>
      )}
    </>
  );
}

type InputProps = Pick<RowProps, 'row' | 'title' | 'isWrong' | 'hasList' | 'onSet'>;

export function InputView({ row, title, isWrong, hasList, onSet }: InputProps) {
  const { store, shell } = useHere();
  const { input, own, now } = row;
  switch (input.type) {
    case 'keycode':
      return <KeycodeInput row={row} isPedals={input.pedals} onSet={onSet} />;
    case 'led':
      return <ColourInput row={row} led={input} onSet={onSet} />;
    case 'colour':
      return <ColourInput row={row} led={null} onSet={onSet} />;
    case 'colourOrOff':
      return <ColourInput row={row} led={null} hasOff onSet={onSet} />;
    case 'haptic':
      return <HapticInput row={row} half={input.half} hasList={hasList} onSet={onSet} />;
    case 'choice': {
      if (input.options.length > MOST_CHIPS) {
        return (
          <select
            className="field-text" aria-label={title} value={input.options.findIndex(({ value }) => value === now)}
            onChange={({ target }) => onSet(input.options[Number(target.value)]!.value)}
          >
            {input.options.map(({ title: words }, i) => <option key={words} value={i}>{words}</option>)}
          </select>
        );
      }
      const Options = input.options.length > MOST_SEGMENTS ? Chips : Segments;
      return <div><Options label={title} options={input.options} on={own} below={now} onPick={(value) => onSet(typeof value === 'boolean' && value === row.otherwise ? null : value)} /></div>;
    }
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
      return <AnimationInput row={row} offers={input.names} title={title} onSet={onSet} />;
    case 'mods':
      return <ModsInput input={input} own={(own as string[] | null) ?? []} title={title} onSet={onSet} />;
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
    case 'lines':
      return <Lines value={String(own ?? '')} aria-label={title} onType={(text) => onSet(text, 'type')} onBlurCapture={store.endStroke} />;
    // these two are only in a keycode's menu, which has them itself
    case 'steps':
    case 'name':
      return null;
    case 'address':
      return (
        <div className="line-up">
          <Text
            value={String(own ?? '')} aria-label={title} placeholder="https://…" isWrong={isWrong}
            onDone={(text) => onSet(text.trim() || null)}
          />
          <Button isSmall disabled={!own} onClick={() => void shell.browse(String(own))}>Open</Button>
        </div>
      );
    case 'wled':
      return <WledInput address={own as string | null} title={title} isWrong={isWrong} onSet={onSet} />;
    case 'matches':
      return <Matches matches={(own as Match[] | null) ?? []} onSet={onSet} />;
    case 'fixed':
      return null;
  }
}
