// What each printed part's colour is. The sketches share it, and it stays in this browser.

export type Finish = 'Matte' | 'Satin' | 'Silk' | 'Metallic' | 'Antique';
export interface Coat {
  colour: string;
  finish: Finish;
}
/** By a group, a half's group (`L_shell`), or one piece (`R_R1_C1`). The narrowest counts. */
export type Paint = Record<string, Coat>;

export const FINISHES: Record<Finish, { roughness: number; metalness: number }> = {
  Matte: { roughness: 0.92, metalness: 0 },
  Satin: { roughness: 0.5, metalness: 0 },
  Silk: { roughness: 0.28, metalness: 0.35 },
  Metallic: { roughness: 0.3, metalness: 0.9 },
  Antique: { roughness: 0.52, metalness: 0.75 },
};

interface Group {
  id: string;
  title: string;
  /** the pieces' names without their half */
  like: RegExp;
  coat: Coat;
  /** the group whose colour it has until it gets its own */
  follows?: string;
}
const coat = (colour: string, finish: Finish = 'Matte'): Coat => ({ colour, finish });
/** As in the user's photos. The first that fits counts. */
export const GROUPS: Group[] = [
  { id: 'shell', title: 'Top shell', like: /^body_(shell|tray)$/, coat: coat('#a9abb3') },
  { id: 'base', title: 'Base and side', like: /^body_(bottom|insert)$/, coat: coat('#2b2a29') },
  { id: 'well', title: 'Key well', like: /^body_keywell$/, coat: coat('#4b4a46') },
  { id: 'palm', title: 'Palm rest', like: /^body_palm$/, coat: coat('#2f2e2c') },
  { id: 'palmbase', title: 'Palm rest base', like: /^body_rest$/, coat: coat('#232322') },
  { id: 'plate', title: 'Front plate', like: /^body_(?!lcd|ringbody|fins|back$)/, coat: coat('#55544f') },
  { id: 'back', title: 'Baseplate', like: /^body_back$/, coat: coat('#55544f'), follows: 'plate' },
  { id: 'fingers', title: 'Finger keycaps', like: /^R\d_C\d$/, coat: coat('#151517', 'Satin') },
  { id: 'thumbs', title: 'Thumb keycaps', like: /^THUMB/, coat: coat('#151517', 'Satin') },
  { id: 'paddles', title: 'Paddles', like: /^PADDLE/, coat: coat('#2f2e2c') },
  { id: 'dpad', title: 'Dpad', like: /^dpad_/, coat: coat('#19191a') },
  { id: 'ball', title: 'Trackball', like: /^ball$/, coat: coat('#c9b49a', 'Silk') },
  { id: 'wheels', title: 'Top encoders', like: /^TOP/, coat: coat('#dfe0dc', 'Satin') },
  { id: 'ring', title: 'Ring encoder', like: /^RING$/, coat: coat('#dfe0dc', 'Satin') },
];
/** One of the photos' balls is black. */
const FIRST: Paint = { L_ball: coat('#17171a', 'Silk') };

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

export const groupOf = (piece: string) => GROUPS.find(({ like }) => like.test(piece.slice(2))) ?? null;
/** What a group has on one half. */
export function coatFor(paint: Paint, side: string, { id, follows, coat: first }: Group): Coat {
  return paint[`${side}_${id}`] ?? paint[id] ?? (follows ? coatFor(paint, side, GROUPS.find((one) => one.id === follows)!) : first);
}
export function coatOf(paint: Paint, piece: string): Coat | null {
  const group = groupOf(piece);
  return group && (paint[piece] ?? coatFor(paint, piece[0]!, group));
}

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
const heard = new Set<() => void>();
export const paints = {
  get: () => kept,
  set(some: Partial<Kept>) {
    kept = { ...kept, ...some };
    localStorage.setItem(KEY, JSON.stringify(kept));
    heard.forEach((tell) => tell());
  },
  subscribe(tell: () => void) {
    heard.add(tell);
    return () => void heard.delete(tell);
  },
};
