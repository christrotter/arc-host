// What the core says of a led, as the model lights it.

import { STRIPE, colourAt, phaseAt } from '../board/moves.ts';
import type { Led } from '../types.ts';
import { type Glow, type Rgb, still } from './lights.ts';

/** What the base effect looks like: only the keyboard knows its colours. */
const BASE = '#e6ebff';

/** How far to the right a part is, 0 to 1, for leds that follow each other. Near enough from the name. */
function acrossOf(name: string): number {
  const isLeft = name.startsWith('L');
  const column = /_C(\d)$/.exec(name)?.[1];
  const within = column ? (Number(column) - 0.5) / 6 : 0.5;
  return column ? (isLeft ? 0.05 + within * 0.33 : 0.62 + within * 0.33) : isLeft ? 0.42 : 0.58;
}
const downOf = (name: string) => Number(/_R(\d)_/.exec(name)?.[1] ?? 5) * 0.045;

const numbers = (css: string) => css.match(/\d+/g)!.map((one) => Number(one) / 255) as Rgb;

export function glowOf(led: Led | null, name: string): Glow {
  if (!led) return still(null);
  if (!led.moves) return still(led.colour ?? (led.isBase ? BASE : null));
  const { moves } = led;
  const across = acrossOf(name);
  // stripes run over the board, so where a part is says which one it's in
  const place = moves.isStriped ? -(across + downOf(name)) / (STRIPE * 2) : 0;
  return { key: JSON.stringify([moves, place]), moves: true, at: (ms) => numbers(colourAt(moves, phaseAt(moves, ms, across) + place)) };
}
