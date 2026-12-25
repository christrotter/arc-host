// What the service says, as `docs/service.md` has it. The names and values in here are the core's: the page shows them
// and sends them back, and never needs to know what one means.

import type { Moves } from './board/moves.ts';

/** A value of the core's. */
export type Value = unknown;
/** A place of the core's: a layer, a part on it, a field of that. */
export type At = Record<string, string>;
/** A change that isn't saved, or that was: the page only passes them on. */
export type Change = { at?: never } & Record<string, unknown>;

export interface Board {
  product: 'keyboard' | 'pedals';
  id: string | null;
  serial: string;
  version: string | null;
  isActive: boolean;
  stage: 'starting' | 'loading' | 'ready' | 'trouble';
  trouble: string | null;
  warning: string | null;
  appLayer: string | null;
  palette: { colours: string[]; isRainbow: boolean } | null;
}

export interface Front {
  bundleId: string | null;
  name: string | null;
  site: string | null;
}

/** What the user has set for the app itself. The service keeps it. */
export interface AppSettings {
  theme?: string;
  appearance?: 'auto' | 'light' | 'dark';
  /** colours of the user's own, next to the named ones */
  colours?: Value[];
  /** haptics that were picked, the last first */
  haptics?: string[];
}

export interface Status {
  boards: Board[];
  /** why the boards are left to another program, if they are */
  away: string | null;
  picked: string | null;
  front: Front;
  browser: string;
  settings: { app: AppSettings; folder: string | null; meetingKeys: boolean };
  version: string;
}

/** What an app layer is for, as the setup has it. */
export interface Match {
  bundleId?: string;
  name?: string;
  /** a site */
  domain?: string;
}

export interface LayerRow {
  name: string;
  title: string;
  /** when it's on */
  words: string;
  colour: string | null;
  /** what an app layer is for, null for the keyboard's own */
  matches: Match[] | null;
  isEdited: boolean;
  hasProblem: boolean;
}

export interface Led {
  colour: string | null;
  /** it shows the base effect, whose colours only the board knows */
  isBase: boolean;
  isBelow: boolean;
  moves: Moves | null;
}

export interface Part {
  title: string;
  words: string;
  caps: { text: string; isBelow: boolean }[];
  label: string | null;
  leds: Led[];
  hasHaptic: boolean;
  isChanged: boolean;
  isEdited: boolean;
  hasProblem: boolean;
}

export interface Ball {
  title: string;
  words: string;
  isChanged: boolean;
  isEdited: boolean;
}

export interface Choice<T = Value> {
  value: T;
  title: string;
}

export type Input =
  | { type: 'keycode'; pedals: boolean }
  | { type: 'led'; cannot: Choice[] }
  | { type: 'colour' | 'animation' | 'text' | 'matches' | 'address' | 'name' | 'fixed' }
  | { type: 'haptic'; half: string | null }
  | { type: 'choice' | 'choices'; options: Choice[] }
  | { type: 'number'; least: number; most: number; step: number; unit: string };

/** A value that can be set, or something in one. */
export interface Row {
  path: string[];
  title: string;
  input: Input;
  /** what the layer itself says, or null */
  own: Value;
  /** what counts */
  now: Value;
  words: string;
  cap: string | null;
  colour: string | null;
  /** which keycode the layer itself has, to find it in the list if its name isn't there */
  number: number | null;
  /** where it's from, if the layer doesn't say it */
  from: string | null;
  note: string | null;
  instead: Choice | null;
}

export interface Field {
  at: At;
  title: string;
  rows: Row[];
  cannot: string | null;
  problem: string | null;
  isEdited: boolean;
  isChanged: boolean;
}

export interface Tab {
  title: string;
  fields: Field[];
}

export interface Editor {
  title: string;
  sections: { title: string; tabs: Tab[] }[];
  /** the edit that puts all of it back as it was made, or null if that changes nothing */
  reset: Edit | null;
}

/** A layer as it looks with the changes that aren't saved. */
export interface Look {
  layer: string;
  title: string;
  layers: LayerRow[];
  parts: Record<string, Part>;
  balls: [Ball, Ball];
  fins: (Led | null)[];
  posts: Led;
  editor: Editor | null;
  edits: { at: At; title: string; was: string; now: string; refused: string | null; theirs: string | null }[];
  problems: { at: At; title: string; why: string }[];
  changes: Change[];
}

export interface Code {
  name: string;
  cap: string;
  title: string;
  /** what it is, as a layer's file can have it under a name that isn't here. Not there while something has still to go in it */
  number?: number;
  also?: string[];
  colour?: string;
}

/** What there is to choose from. */
export interface About {
  keycodes: { title: string; codes: Code[] }[];
  pedalKeycodes: { title: string; codes: Code[] }[];
  colours: { value: Value; title: string; colour: string | null }[];
  animations: { name: string; moves: Moves | null }[];
  haptics: { title: string; effects: Choice<string>[] }[];
}

/** What's open in the editor. */
export type Open = 'layer' | { part: string } | { ball: 'left' | 'right' };

/** One of the core's edits: `do` says which, and the rest goes with it. */
export type Edit = { do: string } & Record<string, Value>;

/** An app on this computer. */
export interface App {
  bundleId: string;
  name: string;
  /** a picture as an address, if it has one */
  icon: string | null;
}
