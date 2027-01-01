// What the service says, as `docs/service.md` has it. The names and values in here are the core's: the page shows them
// and sends them back, and never needs to know what one means.

import type { Moves } from './model/moves.ts';
import type { Print } from './print/paint.ts';

/** A value of the core's. */
export type Value = unknown;
/** A place of the core's: a layer, a part on it, a field of that, a keycode, or something of the keyboard's own. */
export interface At {
  layer?: string;
  part?: string;
  field?: string;
  keycode?: string;
  animation?: string;
  /** one of its settings, or all of them */
  keyboard?: string | true;
  /** what it was made from */
  template?: true;
}
/** A change that isn't saved, or that was: the page only passes them on. */
export type Change = { at?: never } & Record<string, unknown>;

export interface Board {
  product: 'keyboard' | 'pedals';
  /** what it's called */
  name: string;
  /** the left and the right of it */
  sides: [string, string];
  /** the side that the cable is in */
  usb: 'left' | 'right' | null;
  id: string | null;
  serial: string;
  version: string | null;
  isActive: boolean;
  stage: 'starting' | 'loading' | 'ready' | 'restarting' | 'writingOther' | 'flashing' | 'trouble';
  trouble: string | null;
  warning: string | null;
  appLayer: string | null;
  palette: { colours: string[]; isRainbow: boolean } | null;
  /** the trackballs that should be cleaned by now. Null for the pedals */
  trackballsDue: string[] | null;
  /** which demo runs */
  demo: string | null;
  /** what it can show off, or null if it can't. `cannot` is why one can't be started */
  demos: { all: { which: string; title: string; cannot: string | null }[] } | null;
  /** what there is to know about each side */
  facts: { title: string; left: string; right: string; isWrong: boolean }[];
}

/** How WLED is, or null before anything's known. */
export interface Health {
  state: 'fine' | 'warning' | 'trouble' | null;
  why: string | null;
}

/** Whose every step is logged too. */
export type Debug = 'off' | 'service' | 'keyboard' | 'all';

/** Whether macOS lets the service do something. */
export type Allowed = 'yes' | 'no' | 'not asked' | 'not running';

/** A setup from before. */
export interface Backup {
  /** in seconds since 1970 */
  time: number;
  /** how many things are another way on the keyboard now, or null if it can't be read */
  changes: number | null;
}

export interface Front {
  bundleId: string | null;
  name: string | null;
  site: string | null;
}

/** One of a keyboard's trackballs, and how it is since it was cleaned. */
export interface BallCare {
  ball: 'right' | 'left';
  title: string;
  /** a date, such as 2026-12-27 */
  cleaned: string | null;
  days: number | null;
  /** how far it has rolled since then, or since the first recording */
  mm: number;
  /** null without a reminder or a cleaning. 0 or less once it's due */
  dueInDays: number | null;
}

/** A cleaning that the user has entered. */
export interface Mark {
  date: string;
  what: 'cleaned';
  ball: BallCare['ball'];
}

interface Rolled {
  mm: number;
  ms: number;
  stretches: number;
}

/** What's known of a keyboard's trackballs. */
export interface Trackball {
  today: string;
  /** null while the keyboard isn't there */
  records: 'on' | 'off' | 'cannot' | null;
  /** the same in words */
  words: string;
  /** which of them it was last set to record, or null if its firmware can't */
  recorded: Record<BallCare['ball'], boolean> | null;
  /** why the last of it couldn't be kept, if it couldn't */
  trouble: string | null;
  balls: BallCare[];
  days: ({ date: string; clicks: number; lost: number } & Record<BallCare['ball'], Rolled>)[];
  marks: Mark[];
  recordings: { bytes: number; days: number; from: string | null; to: string | null };
  reminder: number | null;
}

/** A day of one measure of a trackball. */
export interface WearPoint {
  date: string;
  /** which cleaning it's after, from 1 on */
  cycle: number;
  /** how far the ball had rolled by then since the cleaning, and since the first recording, in mm */
  rolled: number;
  total: number;
  /** in the measure's unit */
  value: number;
  /** percent worse than clean, that day and over 7 days */
  worse: number;
  line: number;
}

export interface Measure {
  id: string;
  title: string;
  words: string;
  unit: string;
  /** on the graph from the start */
  isShown: boolean;
  days: number;
  clean: number | null;
  now: number | null;
  /** how it is, in words */
  state: string;
  points: WearPoint[];
}

/** How much worse a trackball rolls than when it was clean. */
export interface Wear {
  ball: BallCare['ball'];
  title: string;
  cleanDays: number;
  measures: Measure[];
  /** what else could be taken for dirt */
  changes: { date: string; words: string }[];
  cleaned: string[];
  since: { date: string; rolled: number; total: number }[];
  /** a typical flick's speed in percent of its top, every 10 ms, when it was clean and lately */
  flick: { from: number; to: number; clean: number[] | null; now: number[] | null };
}

/** How a keyboard was in some seconds. */
export interface ScansPoint {
  /** when they start, in seconds since 1970 */
  at: number;
  seconds: number;
  /** scans in a second */
  least: number;
  middle: number;
  most: number;
  /** how many seconds were under the floor */
  under: number;
  longestUs: number;
  /** in all of them */
  storageMs: number;
  pages: number;
  erases: number;
  hostPackets: number;
  /** what follows isn't there for minutes from before it was kept */
  idleMs?: number;
  splitRpcs?: number;
  reads?: number;
  readKb?: number;
  /** the longest */
  storageRunMs?: number;
  /** in percent. Firmware that doesn't say it has null */
  cacheHits?: number | null;
}

export interface Scans {
  /** scans in a second that nothing should take it under */
  floor: number;
  /** when the first second ever was. Null if there's none */
  first: number | null;
  /** how many seconds a point is about */
  every: number;
  points: ScansPoint[];
}

/** Something that happened, which the scans can show. */
export interface ScanMark {
  at: number;
  what: 'save' | 'install' | 'error' | 'layer';
  words: string;
  ms: number | null;
}

/** What happened on a day. What there's nothing about isn't there, or null. */
export interface DayCounts {
  date: string;
  saves?: number;
  /** of one, on average */
  saveMs?: number | null;
  reconnects?: number;
  errors?: number;
  /** how often WLED stopped answering */
  dropouts?: number;
  /** seconds that the keyboard was there and awake */
  used?: number;
  /** how many were pressed, from firmware 6.16 */
  keys?: number | null;
  /** seconds with fewer scans than the floor */
  under: number | null;
  /** how far both balls rolled */
  mm: number | null;
  clicks: number | null;
}

export interface Days {
  floor: number;
  /** the last one is today */
  days: DayCounts[];
  /** how long the keyboard had each app layer in them, the longest first */
  layers: { layer: string; seconds: number }[];
}

/** Firmware that can be installed on a board. */
export interface Build {
  id: string;
  title: string;
  words: string;
  /** where it's on the board now, if it is */
  isOn: string | null;
  /** the board has a newer one */
  isOlder: boolean;
  /** it's from a file that the user has opened */
  isOpened: boolean;
}

/** What the user should know before something is installed. */
export interface Remark {
  words: string;
  /** it can't be installed at all */
  stops: boolean;
  /** the page says it already */
  isKnown: boolean;
}

/** The install that runs, and how the last one ended, until the user has seen it. */
export interface Install {
  now: {
    board: string;
    product: Board['product'];
    /** what the board is called, and the firmware's version */
    name: string;
    title: string | null;
    words: string;
    steps: string[];
    /** how many of them. The next one is where it's at */
    done: number;
    /** it waits for the user to do something */
    isByHand: boolean;
    canCancel: boolean;
    /** `writingOther` says how far it is */
    isLong: boolean;
  } | null;
  ended: { board: string; product: Board['product']; name: string; firmware: string; title: string; words: string; isDone: boolean; isBad: boolean } | null;
}

/** The build that runs, or the last one. */
export interface Building {
  product: Board['product'] | null;
  isRunning: boolean;
  trouble: string | null;
  /** what was built */
  version: string | null;
  lines: string[];
}

/** How it goes with a half that had nothing on it, or how the last one ended. */
export interface Bare {
  words: string;
  steps: string[];
  /** how many of them. The next one is where it's at, or where it stopped */
  done: number;
  /** it waits for the user to do something */
  isByHand: boolean;
  /** what it waits for is that the user says so, here */
  canWrite: boolean;
  canStop: boolean;
  isOver: boolean;
  isBad: boolean;
}

/** What the user has set for the app itself. The service keeps it. */
export interface AppSettings {
  theme?: string;
  appearance?: 'auto' | 'light' | 'dark';
  /** the palette that was picked for each theme, by the theme's id */
  palettes?: Record<string, string>;
  /** colours of the user's own, next to the named ones */
  colours?: Value[];
  /** haptics that were picked, the last first */
  haptics?: string[];
  /** those with a star, which come first in the list */
  stars?: string[];
  /** the palettes that are listed with every theme */
  paletteStars?: string[];
  /** the colours to print a keyboard in that the user tries out, and which a keyboard is shown in */
  print?: Partial<Print>;
  /** whether to look for a newer app each day. It does if this isn't there */
  looksForUpdates?: boolean;
}

export interface Status {
  boards: Board[];
  /** why the boards are left to another program, if they are */
  away: string | null;
  picked: string | null;
  /** whether one of the pedals is in its bootloader. It isn't one of the boards then */
  inBootloader: boolean;
  front: Front;
  browser: string;
  settings: { app: AppSettings; folder: string | null; firmware: string | null; /** in MB, for all logs together and for how the keyboards were */ logSpace: number; metricsSpace: number; debug: Debug; trackballDays: number | null };
  wled: Health & { address: string | null };
  allowed: { site: Allowed; control: Allowed };
  copies: { trouble: string | null };
  /** what a board can be */
  products: { product: Board['product']; name: string }[];
  install: Install;
  building: Building;
  bare: Bare | null;
  /** the folder that they're in */
  logs: string;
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
  | { type: 'animation'; names: string[] }
  | { type: 'colour' | 'colourOrOff' | 'text' | 'lines' | 'matches' | 'address' | 'wled' | 'name' | 'fixed' }
  | { type: 'mods'; left: Choice<string>[]; right: Choice<string>[] }
  | { type: 'steps'; ways: Way[]; steps: Row[] }
  | { type: 'haptic'; half: string | null }
  | { type: 'choice' | 'choices'; options: Choice[] }
  | { type: 'number'; least: number; most: number; step: number; unit: string };

/** What a step can be. */
export interface Way {
  name: string;
  title: string;
  /** what a new one has */
  now: Value;
}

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
  /** the keycode that it is, if that can be changed */
  named: string | null;
  /** whether it can be the tap of a key that does something else while it's held */
  canHold: boolean;
  /** where it's from, if the layer doesn't say it */
  from: string | null;
  /** what it would be without a value here. Null if it needs one, or has none */
  clear: string | null;
  /** the value of that, if it's known */
  otherwise: Value;
  note: string | null;
  /** what the user has to see */
  warning: string | null;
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
  /** the motor to play an effect with whenever this changes */
  feel: Value;
}

export interface Tab {
  title: string;
  fields: Field[];
}

/** Fields that belong together. `column` is where they go beside the picture of what's edited, or on the page of a device. */
export interface Section {
  title: string;
  column: 'left' | 'middle' | 'right' | 'haptic' | 'hardware' | '';
  tabs: Tab[];
}

export interface Editor {
  title: string;
  /** what it does, if that isn't on the page already */
  words: string | null;
  sections: Section[];
  /** the edit that puts all of it back as it was made, or null if that changes nothing */
  reset: Edit | null;
  /** for what can go as a whole. `cannot` is why it can't right now */
  remove: { title: string; edit: Edit; cannot: string | null } | null;
  /** where a keycode is used */
  uses: { at: At; title: string }[];
}

/** A keycode that's open to be changed. */
export interface MadeKeycode {
  name: string;
  /** a free name that says what it does */
  suggested: string;
  /** whether the user has made it, so it can have another name or go */
  isOwn: boolean;
  editor: Editor;
}

/** What a keyboard's setup was made from. */
export interface Template {
  /** its name and version, if the setup says so */
  from: string | null;
  note: string | null;
  /** what the later version that its firmware has would bring */
  upgrade: {
    to: string;
    /** how many things the user has left as they were, so they come along */
    count: number;
    /** what the user has changed as well */
    clashes: { at: At; title: string; ours: string; theirs: string }[];
    notes: string[];
  } | null;
}

/** A layer as it looks with the changes that aren't saved. */
export interface Look {
  layer: string;
  title: string;
  layers: LayerRow[];
  parts: Record<string, Part>;
  balls: [Ball, Ball];
  /** what the keyboard's screens call the layer */
  screen: string;
  fins: (Led | null)[];
  posts: Led;
  editor: Editor | null;
  /** only if the request has one, or has made one */
  keycode: MadeKeycode | null;
  /** only with the keyboard's own settings */
  template: Template | null;
  /** whether a save makes the keyboard start again */
  restarts: boolean;
  edits: {
    at: At;
    title: string;
    was: string;
    now: string;
    refused: string | null;
    theirs: string | null;
    /** whether there's something to go to */
    isThere: boolean;
  }[];
  problems: { at: At; title: string; why: string; isThere: boolean }[];
  changes: Change[];
  /** what the layer that was just copied couldn't bring along */
  leftOut: string[] | null;
}

/** Something that fits what was typed in the search. */
export interface Found {
  at: At;
  title: string;
  /** where it is */
  words: string;
}

export interface Code {
  name: string;
  cap: string;
  title: string;
  /** what it is, as a layer's file can have it under a name that isn't here. Not there while something has still to go in it */
  number?: number;
  /** what the key does held, for one that has another in it for a tap */
  hold?: string;
  also?: string[];
  colour?: string | null;
}

/** What there is to choose from. */
export interface About {
  keycodes: { title: string; codes: Code[] }[];
  pedalKeycodes: { title: string; codes: Code[] }[];
  colours: { value: Value; title: string; colour: string | null }[];
  animations: { name: string; moves: Moves | null }[];
  haptics: { title: string; effects: Choice<string>[] }[];
}

/** What's open on the boards. */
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
