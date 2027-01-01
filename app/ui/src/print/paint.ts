// The colours to try out, and what the user made of them. This computer keeps it with the app's own settings: it's about the
// plastic, so nothing of it is the keyboard's.

import { type Coat, FIRST, type Finish, GROUPS, type Paint, coat, coatFor, isSame } from '../model/coats.ts';

export const FILAMENTS: [string, string][] = [
  ['Black', '#151517'], ['Charcoal', '#2f2e2c'], ['Dark grey', '#55544f'], ['Grey', '#85868a'], ['Light grey', '#a9abb3'], ['White', '#f1f1ee'],
  ['Bone', '#e3d8c0'], ['Beige', '#c9b49a'], ['Brown', '#6b4630'], ['Clay', '#b0683f'], ['Mustard', '#c79a3b'], ['Yellow', '#f0c419'],
  ['Orange', '#ee6b1f'], ['Red', '#c3272b'], ['Wine', '#6d1f2f'], ['Pink', '#ef9ab8'], ['Lilac', '#a991d4'], ['Purple', '#5d3a9b'],
  ['Navy', '#1f2c4d'], ['Blue', '#1f5fbf'], ['Sky', '#7dbbe6'], ['Teal', '#167c80'], ['Mint', '#9fd8c0'], ['Green', '#2f8f46'], ['Olive', '#6b6f3a'],
];
/** Each comes with its finish. */
export const METALS: [string, string, Finish][] = [
  ['Copper', '#d9835c', 'Metallic'], ['Antique copper', '#7d4b36', 'Antique'], ['Silver', '#dcdee2', 'Metallic'],
  ['Antique silver', '#8d8c88', 'Antique'], ['Gold', '#e0b04a', 'Metallic'], ['Titanium', '#98928b', 'Metallic'],
];
export const filamentOf = (hex: string) => [...FILAMENTS, ...METALS].find(([, one]) => one === hex)?.[0] ?? hex;

/** To start from. The first is what the user's own keyboard has. */
export const SCHEMES: Record<string, Paint> = {
  Default: FIRST,
  'Bone and orange': {
    shell: coat('#e3d8c0'), plate: coat('#55544f'), well: coat('#2f2e2c'), base: coat('#55544f'), palm: coat('#6b4630'),
    fingers: coat('#e3d8c0', 'Satin'), thumbs: coat('#ee6b1f', 'Satin'), ball: coat('#ee6b1f', 'Silk'), paddles: coat('#ee6b1f'),
  },
  'Navy and gold': {
    shell: coat('#1f2c4d'), plate: coat('#151517'), well: coat('#151517'), base: coat('#151517'), palm: coat('#1f2c4d'), palmbase: coat('#151517'),
    ball: coat('#e0b04a', 'Metallic'), paddles: coat('#e0b04a', 'Metallic'),
  },
};

/** What's kept. */
export interface Print {
  /** what's being tried out */
  paint: Paint;
  /** the user's own, by name */
  schemes: Record<string, Paint>;
  /** colours that the user made, to use again */
  colours: string[];
  /** what a keyboard is shown in, by its id */
  used: Record<string, Paint>;
}
export const printOf = (kept: Partial<Print> | undefined): Print => ({ paint: FIRST, schemes: {}, colours: [], used: {}, ...kept });

/** A keyboard shown in what it has without a choice doesn't need one. */
export function using(used: Print['used'], id: string, paint: Paint): Print['used'] {
  const { [id]: _, ...rest } = used;
  return isSame(paint, FIRST) ? rest : { ...rest, [id]: paint };
}

/** One key cap or the like, and not a piece of the case. */
export const isPart = (piece: string) => /^[LR]_(R\d|THUMB|PADDLE|TOP|RING|ball)/.test(piece);

/** What to print in which colour, a line for each group. What's different about one piece is under its group. */
export function listOf(paint: Paint, titleOf: (piece: string) => string): string {
  const say = ({ colour, finish }: Coat) => {
    const name = filamentOf(colour);
    return `${name}${name === colour ? '' : ` (${colour})`}, ${finish.toLowerCase()}`;
  };
  return GROUPS.map((group) => {
    const [left, right] = [say(coatFor(paint, 'L', group)), say(coatFor(paint, 'R', group))];
    const ones = Object.entries(paint)
      .filter(([key]) => /^[LR]_/.test(key) && key.slice(2) !== group.id && GROUPS.find(({ like }) => like.test(key.slice(2))) === group)
      .map(([key, one]) => `\n  ${titleOf(key)}: ${say(one)}`);
    return `${group.title}: ${left === right ? left : `left ${left}; right ${right}`}${ones.join('')}`;
  }).join('\n');
}
