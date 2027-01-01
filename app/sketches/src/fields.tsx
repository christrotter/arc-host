// The pieces that the sketched editors share. They have the app's own controls and classes, so a theme fits them too.

import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { ANIMATIONS, CODES, COLOURS, type Code, HAPTICS, TRIGGERS } from './data.ts';
import { BELOW, type Look } from './looks.ts';

export function Box({ title, value, isDefault, onClear, children, className }: {
  title: string; value?: string; isDefault?: boolean; onClear?(): void; children?: ReactNode; className?: string;
}) {
  return (
    <section className={`box ${className ?? ''}`} aria-label={title}>
      <header>
        <h2>{title}</h2>
        {value && <b className={names({ dim: isDefault })}>{isDefault ? `Default: ${value}` : value}</b>}
        <span className="grow" />
        {onClear && !isDefault && <Button isSmall onClick={onClear}>Clear setting</Button>}
      </header>
      {children}
    </section>
  );
}

/** `null` is what the layer below or the keyboard has. */
export function Colours({ title = 'Colour', value, below, onSet, isSmall }: {
  title?: string; value: string | null; /** what it is without one. null is nothing */ below: string | null; onSet(value: string | null): void; isSmall?: boolean;
}) {
  const nameOf = (hex: string) => COLOURS.find(([, one]) => one === hex)?.[0] ?? (hex === BELOW ? 'White' : hex);
  return (
    <Box title={title} value={value || below ? nameOf((value ?? below)!) : 'None'} isDefault={value === null && !!below} {...(value && { onClear: () => onSet(null) })}>
      <div className={names({ swatches: true, tight: isSmall })} role="group" aria-label={title}>
        {COLOURS.map(([name, hex]) => (
          <button
            key={hex} type="button" title={name} aria-label={name} aria-pressed={hex === value} style={{ '--led': hex } as React.CSSProperties}
            className={names({ swatch: true, on: hex === value, below: value === null && hex === below })} onClick={() => onSet(hex)}
          />
        ))}
        <button type="button" className="swatch" title="Custom colour" aria-label="Custom colour">+</button>
      </div>
    </Box>
  );
}

export function Haptic({ title = 'Haptic', value, onSet, isSmall }: { title?: string; value: string | null; onSet(value: string | null): void; isSmall?: boolean }) {
  const [stars, setStars] = useState([HAPTICS[0]!]);
  const [isAll, setAll] = useState(false);
  const [trigger, setTrigger] = useState(TRIGGERS[0]!);
  const shown = isAll ? HAPTICS : HAPTICS.filter((one) => stars.includes(one) || one === value);
  return (
    <Box title={title} value={value ?? HAPTICS[0]!} isDefault={value === null} onClear={() => onSet(null)}>
      <ul className="picks">
        {shown.map((one) => (
          <li key={one}>
            <button type="button" className={names({ pick: true, on: one === value, below: value === null && one === HAPTICS[0] })} onClick={() => onSet(one)}>{one}</button>
            <button
              type="button" className="star" aria-pressed={stars.includes(one)} title={stars.includes(one) ? 'Remove the star' : 'Star it'}
              onClick={() => setStars(stars.includes(one) ? stars.filter((it) => it !== one) : [...stars, one])}
            >
              {stars.includes(one) ? '★' : '☆'}
            </button>
          </li>
        ))}
      </ul>
      <Button isSmall look="plain" onClick={() => setAll(!isAll)}>{isAll ? 'Show starred' : 'Show all…'}</Button>
      {!isSmall && (
        <label className="under">Triggers on
          <Segments label="Triggers on" options={TRIGGERS.map((one) => ({ value: one, title: one }))} on={trigger} onPick={setTrigger} />
        </label>
      )}
    </Box>
  );
}

type Moving = Pick<Look, 'animation' | 'period' | 'depth' | 'second'>;

/** It plays on the model as it's set. */
export function Animation({ title = 'Animation', value, onSet }: { title?: string; value: Moving; onSet(value: Moving): void }) {
  const { animation = 'None', period = 2000, depth = 80, second = '#7a00ff' } = value;
  const isOn = animation !== 'None';
  return (
    <Box title={title}>
      <select className="field-text" aria-label={title} value={animation} onChange={({ target }) => onSet({ ...value, animation: target.value })}>
        {ANIMATIONS.map((one) => <option key={one}>{one}</option>)}
      </select>
      {isOn && (
        <div className="sliders">
          {animation !== 'Volume' && <Slider title="One cycle" value={period} least={200} most={8000} step={100} unit="ms" onSet={(it) => onSet({ ...value, animation, period: it })} />}
          <Slider title="Depth" value={depth} least={0} most={100} step={5} unit="%" onSet={(it) => onSet({ ...value, animation, depth: it })} />
        </div>
      )}
      {animation === 'Two colours' && (
        <div className="swatches tight" role="group" aria-label="Towards">
          {COLOURS.slice(0, 17).map(([name, hex]) => <button key={hex} type="button" title={`Towards ${name}`} aria-label={`Towards ${name}`} style={{ '--led': hex } as React.CSSProperties} className={names({ swatch: true, on: hex === second })} onClick={() => onSet({ ...value, second: hex })} />)}
        </div>
      )}
    </Box>
  );
}

export function Slider({ title, value, least, most, step, unit, onSet }: {
  title: string; value: number; least: number; most: number; step: number; unit: string; onSet(value: number): void;
}) {
  return (
    <label className="slider">
      <span>{title} <b>{value.toLocaleString('en')} {unit}</b></span>
      <input type="range" min={least} max={most} step={step} value={value} onChange={({ target }) => onSet(Number(target.value))} />
    </label>
  );
}

/** A list of keycodes with its search field. */
export function Codes({ value, onPick, onClose, isFocused }: { value: string; onPick(code: Code): void; onClose?(): void; isFocused?: boolean }) {
  const [text, setText] = useState('');
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => void (isFocused && field.current?.focus()), [isFocused]);
  const found = useMemo(() => {
    const wanted = text.trim().toLowerCase();
    return CODES.filter(({ cap, title, name }) => !wanted || [cap, title, name].some((one) => one.toLowerCase().includes(wanted)));
  }, [text]);
  const groups = [...new Set(found.map(({ group }) => group))];
  return (
    <div className="codes">
      <div className="inline">
        <input
          ref={field} className="field-text" placeholder="Search or type a keycode" value={text} onChange={({ target }) => setText(target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && found[0]) onPick(found[0]);
            if (event.key === 'Escape' && onClose) {
              event.stopPropagation();
              onClose();
            }
          }}
        />
        {onClose && <Button onClick={onClose}>Back</Button>}
      </div>
      <ul>
        {groups.map((group) => (
          <li key={group}>
            <h3>{group}</h3>
            {found.filter((one) => one.group === group).map((code) => (
              <button key={code.name} type="button" className={names({ pick: true, on: code.cap === value })} onClick={() => onPick(code)}>
                <b>{code.cap}</b><span>{code.title}</span><i>{code.name}</i>
              </button>
            ))}
          </li>
        ))}
        {!found.length && <li className="note">No match.</li>}
      </ul>
    </div>
  );
}

/** Takes the next key that's pressed. */
export function Record({ onPick }: { onPick(cap: string): void }) {
  const [isOn, setOn] = useState(false);
  useEffect(() => {
    if (!isOn) return;
    const press = (event: KeyboardEvent) => {
      if (['Meta', 'Shift', 'Alt', 'Control'].includes(event.key)) return;
      event.preventDefault();
      event.stopPropagation();
      setOn(false);
      if (event.key === 'Escape') return;
      const key = ({ ' ': '␣', Enter: '↩', Backspace: '⌫', Tab: '⇥' } as Record<string, string>)[event.key] ?? event.key.toUpperCase();
      const mods = [event.ctrlKey && '⌃', event.altKey && '⌥', event.shiftKey && '⇧', event.metaKey && '⌘'].filter(Boolean).join('');
      onPick(mods ? `${mods} ${key}` : key);
    };
    window.addEventListener('keydown', press, true);
    return () => window.removeEventListener('keydown', press, true);
  }, [isOn, onPick]);
  return (
    <Button className={names({ record: true, waits: isOn })} title="Esc to cancel" onClick={() => setOn(!isOn)}>
      {isOn ? 'Press a key...' : 'Record'} <i />
    </Button>
  );
}
