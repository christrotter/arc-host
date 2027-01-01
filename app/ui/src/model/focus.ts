// Which part the Tab and arrow keys go to.

/** A device's file, as far as the page reads it: what its parts are called on the left and on the right. */
export interface Device {
  parts: { names: string[]; kind: string }[];
}
type Kind = 'panel' | 'ring' | 'key' | 'thumb' | 'paddle' | 'dpad' | 'wheel' | 'main' | 'secondary' | 'side';

/** What's there to go to, and where. */
export interface Spot {
  name: string;
  kind: Kind | 'ball';
  bounds: [left: number, top: number, right: number, bottom: number];
}

type Way = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown';

const KINDS: Spot['kind'][][] = [['key'], ['thumb'], ['paddle'], ['dpad'], ['wheel', 'ring'], ['ball'], ['main', 'secondary', 'side'], ['panel']];

/** The parts as Tab goes through them: the keys row by row, then what's round them, not the order they're drawn in. */
export function inOrder<S extends Omit<Spot, 'bounds'>>(parts: S[]): S[] {
  const rank = (part: S) => KINDS.findIndex((kinds) => kinds.includes(part.kind));
  return [...parts].sort((a, b) => rank(a) - rank(b) || (a.name < b.name ? -1 : 1));
}

const middle = ({ bounds: [left, top, right, bottom] }: Spot) => [(left + right) / 2, (top + bottom) / 2] as const;

/** The nearest part that way: straight ahead counts for more than off to the side. */
export function nearest<S extends Spot>(parts: S[], from: S, way: Way): S | null {
  const [x, y] = middle(from);
  const isAcross = way === 'ArrowLeft' || way === 'ArrowRight';
  const sign = way === 'ArrowRight' || way === 'ArrowDown' ? 1 : -1;
  let best: { part: S; cost: number } | null = null;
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
