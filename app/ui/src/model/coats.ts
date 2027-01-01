// What each printed part's colour and finish are.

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

export interface Group {
  id: string;
  title: string;
  /** the pieces' names without their half */
  like: RegExp;
  coat: Coat;
  /** the group whose colour it has until it gets its own */
  follows?: string;
}
export const coat = (colour: string, finish: Finish = 'Matte'): Coat => ({ colour, finish });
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
export const FIRST: Paint = { L_ball: coat('#17171a', 'Silk') };

export const groupOf = (piece: string) => GROUPS.find(({ like }) => like.test(piece.slice(2))) ?? null;
/** What a group has on one half. */
export function coatFor(paint: Paint, side: string, { id, follows, coat: first }: Group): Coat {
  return paint[`${side}_${id}`] ?? paint[id] ?? (follows ? coatFor(paint, side, GROUPS.find((one) => one.id === follows)!) : first);
}
export function coatOf(paint: Paint, piece: string): Coat | null {
  const group = groupOf(piece);
  return group && (paint[piece] ?? coatFor(paint, piece[0]!, group));
}

/** How much of the keyboard a colour goes on: both halves of the group, one half of it, or the one piece. */
export type Reach = 'both' | 'half' | 'one';
export const isIn = (piece: string, reach: Reach, one: string) =>
  (reach === 'one' ? one === piece : groupOf(one)?.id === groupOf(piece)?.id && (reach === 'both' || one[0] === piece[0]));

/** The paint with a piece's coat changed. Narrower ones that it covers go, or those pieces would stay as they were. */
export function painting(paint: Paint, piece: string, reach: Reach, some: Partial<Coat>): Paint {
  const { id } = groupOf(piece)!;
  const side = piece[0]!;
  const key = reach === 'one' ? piece : reach === 'half' ? `${side}_${id}` : id;
  const isCovered = (one: string) => {
    if (reach === 'one' || one === key) return one === key;
    const isIts = one === id || /^[LR]_/.test(one) && (one.slice(2) === id || groupOf(one)?.id === id);
    return isIts && (reach === 'both' || one !== id && one[0] === side);
  };
  const kept = Object.entries(paint).filter(([one]) => !isCovered(one));
  return { ...Object.fromEntries(kept), [key]: { ...coatOf(paint, piece)!, ...some } };
}

/** Whether two come to the same, whatever the order they were painted in. */
export function isSame(one: Paint, other: Paint) {
  const [a, b] = [one, other].map((paint) => JSON.stringify(Object.entries(paint).map(([key, { colour, finish }]) => [key, colour, finish]).sort()));
  return a === b;
}

/** What everything's painted in now: what's being tried out, or else what the keyboard on show has. */
let worn: Paint = FIRST;
let tried: Paint | null = null;
const heard = new Set<() => void>();
const tell = () => heard.forEach((one) => one());
export const painted = {
  get: () => tried ?? worn,
  wear(paint: Paint) {
    worn = paint;
    tell();
  },
  /** Null once it's over. */
  try(paint: Paint | null) {
    tried = paint;
    tell();
  },
  subscribe(hear: () => void) {
    heard.add(hear);
    return () => void heard.delete(hear);
  },
};
