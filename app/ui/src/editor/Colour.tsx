// The inputs for a led and for a colour: every colour at a glance, the user's own, and a pad for any other.

import { type PointerEvent, useEffect, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import type { Choice, Row, Value } from '../types.ts';

const same = (a: Value, b: Value) => JSON.stringify(a) === JSON.stringify(b);
/** A hue and saturation as the core writes them, 0 to 255 each. */
const isPair = (value: Value): value is [number, number] => Array.isArray(value) && value.length === 2;
/** The nearest hue and saturation to a colour as a screen has it. */
function pairOf(hex: string | null): [number, number] | null {
  if (!hex) return null;
  const rgb = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)) as [number, number, number];
  const [most, range] = [Math.max(...rgb), Math.max(...rgb) - Math.min(...rgb)];
  const [red, green, blue] = rgb;
  if (range === 0) return [0, 0];
  const sixth = most === red ? ((green - blue) / range + 6) % 6 : most === green ? (blue - red) / range + 2 : (red - green) / range + 4;
  return [Math.round((sixth * 255) / 6), Math.round((range * 255) / most)];
}

/** At its brightest, as a led shows it. */
const cssOf = ([hue, saturation]: [number, number]) => `hwb(${(hue * 360) / 255} ${100 - (saturation * 100) / 255}% 0%)`;

interface Props {
  row: Row;
  /** off and the base effect too, but for those that the layer can't have here */
  led: { cannot: Choice[] } | null;
  /** off too, where there's no base effect */
  hasOff?: boolean;
  onSet(value: Value, stroke?: string): void;
}

export function ColourInput({ row, led, hasOff = false, onSet }: Props) {
  const { store } = useHere();
  const { about, status } = useStore();
  const [isMixing, setMixing] = useState(false);
  const own = status?.settings.app.colours ?? [];
  const named = (about?.colours ?? []).filter(({ colour, title }) => led || colour || (hasOff && title === 'off'));
  // the keyboard's files have some of the named ones as numbers
  const isNamed = named.some(({ value, colour }) => same(value, row.own) || (!!colour && colour === row.colour));
  const isOwn = own.some((one) => same(one, row.own));
  // what's set may be none of them
  const more = [...own, ...(isNamed || isOwn ? [] : [row.own])].filter(isPair);
  const swatch = (value: Value, title: string, colour: string | null, isFirst = false) => {
    const cannot = led?.cannot.find((one) => same(one.value, value))?.title;
    const isOn = row.own !== null && (same(value, row.own) || (!!colour && colour === row.colour && !isOwn));
    const isBelow = row.own === null && !isFirst && (same(value, row.now) || (!!colour && colour === row.colour));
    return (
      <button
        key={JSON.stringify(value)} type="button" title={cannot ? `${title}: ${cannot}` : title} aria-label={title} aria-pressed={isOn}
        disabled={!!cannot} style={colour ? ({ '--led': colour } as React.CSSProperties) : undefined}
        className={names({ swatch: true, on: isOn, below: isBelow, off: !colour && title === 'off', base: !colour && title !== 'off' })}
        onClick={() => onSet(value)}
        onContextMenu={(event) => {
          if (!own.some((one) => same(one, value))) return;
          event.preventDefault();
          store.set({ colours: own.filter((one) => !same(one, value)) });
        }}
      />
    );
  };
  return (
    <>
      <div className="swatches" role="group" aria-label="Colours">
        <button
          type="button" className={names({ swatch: true, clear: true, on: row.own === null })} aria-pressed={row.own === null}
          title="Leave it to the layer below" aria-label="Leave it to the layer below" onClick={() => onSet(null)}
        />
        {named.map(({ value, title, colour }) => swatch(value, title, colour))}
        {more.map((value) => swatch(value, `Hue ${value[0]}, saturation ${value[1]}. Right-click forgets it`, cssOf(value)))}
        <button
          type="button" className="swatch" title="Another colour" aria-label="Another colour" aria-expanded={isMixing}
          onClick={() => setMixing(!isMixing)}
        >
          {isMixing ? '–' : '+'}
        </button>
      </div>
      {isMixing && (
        <Pad
          value={isPair(row.now) ? row.now : pairOf(row.colour)} onSet={onSet}
          isKept={!isPair(row.own) || own.some((one) => same(one, row.own))}
          onKeep={() => store.set({ colours: [...own, row.own] })}
        />
      )}
    </>
  );
}

interface PadProps {
  value: [number, number] | null;
  isKept: boolean;
  onSet(value: [number, number], stroke: string): void;
  onKeep(): void;
}

/** Every colour that a led has: the hue across, paler further down. */
function Pad({ value, isKept, onSet, onKeep }: PadProps) {
  const { store } = useHere();
  const [stroke, setStroke] = useState<string | null>(null);
  useEffect(() => () => void store.endStroke(), [store]);
  const move = (event: PointerEvent, on: string) => {
    const box = event.currentTarget.getBoundingClientRect();
    const at = (part: number) => Math.round(255 * Math.max(0, Math.min(1, part)));
    onSet([at((event.clientX - box.left) / box.width), 255 - at((event.clientY - box.top) / box.height)], on);
  };
  return (
    <>
      <div
        className="pad" role="application" aria-label="Hue and saturation"
        onPointerDown={(event) => {
          const on = `pad ${event.timeStamp}`;
          event.currentTarget.setPointerCapture(event.pointerId);
          setStroke(on);
          move(event, on);
        }}
        onPointerMove={(event) => stroke && move(event, stroke)}
        onPointerUp={() => setStroke(null)}
      >
        {value && <i style={{ left: `${(value[0] * 100) / 255}%`, top: `${100 - (value[1] * 100) / 255}%`, background: cssOf(value) }} />}
      </div>
      <div className="line-up">
        <span className="note">{value ? `Hue ${value[0]}, saturation ${value[1]}` : 'Pick one from it'}</span>
        {value && !isKept && <Button isSmall onClick={onKeep}>Keep it with the others</Button>}
      </div>
    </>
  );
}
