// How animated leds look at a moment, from what the core says of them.

export interface Moves {
  /** ms in a cycle */
  period: number;
  /** evenly spread over a cycle */
  colours: string[];
  /** each led later than the one to its right, by a cycle over the whole board */
  isStaggered: boolean;
  /** as diagonal stripes that move over the board */
  isStriped: boolean;
}

const wrap = (n: number) => ((n % 1) + 1) % 1;

/** Where in its cycle a led is, 0 to 1. `across` is how far to the right it is, 0 to 1. */
export const phaseAt = ({ period, isStaggered }: Moves, ms: number, across: number) =>
  wrap(ms / period + (isStaggered ? across : 0));

const parts = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

/** The colour at a point of the cycle, between the two that are nearest. */
export function colourAt({ colours }: Moves, phase: number): string {
  const at = wrap(phase) * colours.length;
  const from = Math.floor(at) % colours.length;
  const [a, b] = [parts(colours[from]!), parts(colours[(from + 1) % colours.length]!)];
  const mixed = a.map((one, i) => Math.round(one + (b[i]! - one) * (at - Math.floor(at))));
  return `rgb(${mixed.join(' ')})`;
}

/** A stripe's width along both sides of the board, as a share of the board's width. */
export const STRIPE = 24 / 224;
