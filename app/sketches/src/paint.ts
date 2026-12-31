// The colours to try out, and what the user made of them. It stays in this browser.

import { type Coat, FIRST, type Finish, type Paint, coat, painted } from '../../ui/src/model/coats.ts';

export { type Coat, FINISHES, type Finish, GROUPS, type Paint, coatFor, coatOf, groupOf } from '../../ui/src/model/coats.ts';

const COLOURS: [string, string][] = [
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
export { COLOURS as FILAMENTS };
export const filamentOf = (hex: string) => [...COLOURS, ...METALS].find(([, one]) => one === hex)?.[0] ?? hex;

const all = (some: Record<string, Coat>): Paint => some;
export const SCHEMES: Record<string, Paint> = {
  'As it is now': FIRST,
  'Bone and orange': all({
    shell: coat('#e3d8c0'), plate: coat('#55544f'), well: coat('#2f2e2c'), base: coat('#55544f'), palm: coat('#6b4630'),
    fingers: coat('#e3d8c0', 'Satin'), thumbs: coat('#ee6b1f', 'Satin'), ball: coat('#ee6b1f', 'Silk'), paddles: coat('#ee6b1f'),
  }),
  'Navy and gold': all({
    shell: coat('#1f2c4d'), plate: coat('#151517'), well: coat('#151517'), base: coat('#151517'), palm: coat('#1f2c4d'), palmbase: coat('#151517'),
    ball: coat('#e0b04a', 'Metallic'), paddles: coat('#e0b04a', 'Metallic'),
  }),
};

const KEY = 'arc-sketch-paint';
interface Kept {
  paint: Paint;
  /** the user's own, by name */
  schemes: Record<string, Paint>;
  /** colours that the user made, to use again */
  colours: string[];
}
const read = (): Kept => {
  try {
    return { paint: FIRST, schemes: {}, colours: [], ...(JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Kept>) };
  } catch {
    return { paint: FIRST, schemes: {}, colours: [] };
  }
};
let kept = read();
painted.set(kept.paint);
const heard = new Set<() => void>();
export const paints = {
  get: () => kept,
  set(some: Partial<Kept>) {
    kept = { ...kept, ...some };
    painted.set(kept.paint);
    localStorage.setItem(KEY, JSON.stringify(kept));
    heard.forEach((tell) => tell());
  },
  subscribe(tell: () => void) {
    heard.add(tell);
    return () => void heard.delete(tell);
  },
};
