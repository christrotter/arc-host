// Which part the Tab and arrow keys go to.

import type { Kind, PartShapes } from './geometry.ts';

type Way = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown';

const KINDS: Kind[][] = [['key'], ['thumb'], ['paddle'], ['dpad'], ['wheel', 'ring'], ['main', 'secondary', 'side'], ['panel']];

/** The parts as Tab goes through them: the keys row by row, then what's round them, not the order they're drawn in. */
export function inOrder(parts: PartShapes[]): PartShapes[] {
  const rank = (part: PartShapes) => KINDS.findIndex((kinds) => kinds.includes(part.kind));
  return [...parts].sort((a, b) => rank(a) - rank(b) || (a.name < b.name ? -1 : 1));
}

const middle = ({ bounds: [left, top, right, bottom] }: PartShapes) => [(left + right) / 2, (top + bottom) / 2] as const;

/** The nearest part that way: straight ahead counts for more than off to the side. */
export function nearest(parts: PartShapes[], from: PartShapes, way: Way): PartShapes | null {
  const [x, y] = middle(from);
  const isAcross = way === 'ArrowLeft' || way === 'ArrowRight';
  const sign = way === 'ArrowRight' || way === 'ArrowDown' ? 1 : -1;
  let best: { part: PartShapes; cost: number } | null = null;
  for (const part of parts) {
    const [toX, toY] = middle(part);
    const along = sign * (isAcross ? toX - x : toY - y);
    const aside = Math.abs(isAcross ? toY - y : toX - x);
    if (along <= 1 || aside > 1.5 * along) continue;
    const cost = along + 2 * aside;
    if (!best || cost < best.cost) best = { part, cost };
  }
  return best?.part ?? null;
}

export const isWay = (key: string): key is Way => ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(key);
