// Made up, so that no one's own layers are in a sketch. Names and ranges are the core's where it has them.

import type { Look } from './looks.ts';

export const COLOURS: [string, string][] = [
  ['Red', '#ff0000'], ['Coral', '#ff7c4d'], ['Orange', '#ff8000'], ['Amber', '#ffbf26'], ['Gold', '#ffd900'], ['Yellow', '#ffff00'],
  ['Lime', '#80ff00'], ['Green', '#00ff00'], ['Spring', '#00ff80'], ['Mint', '#a6fff0'], ['Cyan', '#00ffff'], ['Sky', '#99f5ff'],
  ['Blue', '#0000ff'], ['Purple', '#7a00ff'], ['Magenta', '#ff00ff'], ['Pink', '#ff80bf'], ['White', '#ffffff'], ['Off', '#000000'],
];
export const HAPTICS = ['Sharp click 100%', 'Strong click 1, 100%', 'Soft bump 60%', 'Double click 100%', 'Soft fuzz 60%', 'Short buzz 47%'];
export const TRIGGERS = ['Press', 'Both', 'Release'];
export const ANIMATIONS = ['None', 'Breathe', 'Blink', 'Two colours', 'Volume'];

export interface Code {
  cap: string;
  title: string;
  name: string;
  group: string;
}
const letters = [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'].map((cap) => ({ cap, title: `The letter ${cap}`, name: `KC_${cap}`, group: 'Letters and numbers' }));
export const CODES: Code[] = [
  { cap: 'HELLO', title: 'Types “hello”', name: 'HELLO', group: 'Custom' },
  { cap: 'COPY ALL', title: '⌘A, then ⌘C', name: 'COPY_ALL', group: 'Custom' },
  { cap: 'NAV', title: 'NAV layer', name: 'MO(_NAV)', group: 'Layers' },
  { cap: 'NAV LOCK', title: 'Toggle NAV', name: 'TG(_NAV)', group: 'Layers' },
  ...letters,
  { cap: '⇧', title: 'Shift', name: 'KC_LSFT', group: 'Modifiers' },
  { cap: '⌃', title: 'Control', name: 'KC_LCTL', group: 'Modifiers' },
  { cap: '⌥', title: 'Option', name: 'KC_LOPT', group: 'Modifiers' },
  { cap: '⌘', title: 'Command', name: 'KC_LCMD', group: 'Modifiers' },
  { cap: '␣', title: 'Space', name: 'KC_SPC', group: 'Editing' },
  { cap: '↩', title: 'Return', name: 'KC_ENT', group: 'Editing' },
  { cap: '⌫', title: 'Delete', name: 'KC_BSPC', group: 'Editing' },
  { cap: '⇥', title: 'Tab', name: 'KC_TAB', group: 'Editing' },
  { cap: '⌘ Z', title: 'Undo', name: 'LGUI(KC_Z)', group: 'Editing' },
  { cap: '⇧⌘ Z', title: 'Redo', name: 'SGUI(KC_Z)', group: 'Editing' },
  { cap: 'vol −', title: 'Volume down', name: 'KC_VOLD', group: 'Media' },
  { cap: 'vol +', title: 'Volume up', name: 'KC_VOLU', group: 'Media' },
  { cap: 'scroll ↑', title: 'Scrolls up', name: 'MS_WHLU', group: 'Mouse' },
  { cap: 'scroll ↓', title: 'Scrolls down', name: 'MS_WHLD', group: 'Mouse' },
  { cap: 'click', title: 'Left click', name: 'MS_BTN1', group: 'Mouse' },
];
export const codeOf = (cap: string): Code => CODES.find((one) => one.cap === cap) ?? { cap, title: cap, name: cap, group: '' };

const RIGHT = ['67890-', 'YUIOP=', "HJKL';", 'NM,./⇧'];
const LEFT = ['~12345', '⇥QWERT', '⎋ASDFG', '⇧ZXCVB'];
function base(): Record<string, Look> {
  const all: Record<string, Look> = {};
  for (const [side, rows] of [['L', LEFT], ['R', RIGHT]] as const) {
    rows.forEach((row, r) => [...row].forEach((text, c) => (all[`${side}_R${r + 1}_C${c + 1}`] = { text, led: null })));
    ['↩', 'NAV', '␣', '⌫', '⌘'].forEach((text, i) => (all[`${side}_THUMB_${i + 1}`] = { text, led: ['#00ff80', '#00ffff', '#ffffff', '#80ff00', '#7a00ff'][i]! }));
    ['copy', 'paste', 'undo'].forEach((text, i) => (all[`${side}_PADDLE_${i + 1}`] = { text, led: null }));
    Object.entries({ UP: 'scroll ↑', RIGHT: '⇥', DOWN: 'scroll ↓', LEFT: '⌫', PRESS: 'click' }).forEach(([way, text]) => (all[`${side}_DPAD_${way}`] = { text, led: '#00ff00' }));
    all[`${side}_RING`] = { text: 'vol − / vol +', led: '#ffbf26' };
    all[`${side}_TOP_UPPER`] = { text: '⌘ Z / ⇧⌘ Z', led: '#80ff00' };
    all[`${side}_TOP_LOWER`] = { text: 'scroll ↑ / scroll ↓', led: '#00ffff' };
    all[`${side}_PANEL_LOGO`] = { text: '', led: '#00ffff' };
    all[`${side}_PANEL_SURROUND`] = { text: '', led: null };
    all[`${side}_ball`] = { text: side === 'L' ? 'scrolls' : 'moves the pointer', led: null };
  }
  for (const [part, led] of Object.entries({ R_R2_C5: '#ffff00', L_R1_C1: '#00ffff', L_R2_C1: '#ffd900', L_R4_C1: '#ff8000', R_R1_C6: '#00ffff', R_R2_C6: '#00ffff', R_R4_C6: '#7a00ff', R_R1_C4: '#ff80bf' })) all[part]!.led = led;
  for (const part of ['L_R1_C3', 'L_R1_C5', 'L_R1_C6', 'R_R1_C2', 'R_R1_C3', 'L_R3_C1']) all[part]!.led = '#000000';
  return all;
}

export interface Layer {
  name: string;
  /** what the keyboard's screen calls it */
  screen: string;
  when: string;
  colour: string;
  isApp?: boolean;
}
export const LAYERS: Layer[] = [
  { name: 'QWERTY', screen: 'QWERTY', when: 'Always on', colour: '#ffffff' },
  // it has a fin of its own, and leaves the screen to the layer below
  { name: 'MOUSE', screen: 'QWERTY', when: 'On when a trackball moves', colour: '#ff80bf' },
  { name: 'SYMBOLS', screen: 'SYMBOLS', when: 'Hold right thumb 2', colour: '#ffd900' },
  { name: 'NAV', screen: 'NAV', when: 'Hold left thumb 2', colour: '#00ffff' },
  { name: 'Calculator', screen: 'CALC', when: 'Calculator', colour: '#ff8000', isApp: true },
];
/** From front to back: the layer, shift, command, and the mouse layer. */
export const finsOf = ({ name, colour }: Layer): (string | null)[] => (name === 'MOUSE' ? [LAYERS[0]!.colour, null, null, colour] : [colour, null, null, null]);

export type Mark = 'unsaved' | 'problem' | 'changed' | 'haptic';
/** What a real keyboard would have by itself: a keycode that's gone, and some that aren't the default. */
export const MARKS: Record<string, Partial<Record<Mark, string[]>>> = {
  QWERTY: { changed: ['L_R1_C1', 'R_R2_C5', 'R_R4_C6', 'L_THUMB_3', 'R_RING'], haptic: ['R_R4_C6', 'R_THUMB_4', 'L_DPAD_PRESS'] },
  SYMBOLS: { problem: ['R_R4_C5'], changed: ['L_R2_C3', 'R_R3_C5'] },
  NAV: { changed: ['R_R3_C1', 'R_R3_C2', 'R_R3_C3', 'R_R3_C4'], haptic: ['R_R3_C1'] },
};

/** What the layers over QWERTY set, by half, row and column. */
const OWN: Record<string, Record<string, string>> = {
  MOUSE: { R_R3_C1: 'click', R_R3_C2: 'right click', R_R3_C3: 'middle', R_R2_C2: 'scroll ↑', R_R4_C2: 'scroll ↓', L_R3_C5: 'click', L_R3_C4: 'right click' },
  SYMBOLS: {
    ...Object.fromEntries([...'!@#$%'].map((one, i) => [`L_R2_C${i + 2}`, one])), ...Object.fromEntries([...'^&*()'].map((one, i) => [`R_R2_C${i + 1}`, one])),
    ...Object.fromEntries([...'-=[]\\'].map((one, i) => [`R_R3_C${i + 1}`, one])), ...Object.fromEntries([...'_+{}|'].map((one, i) => [`R_R4_C${i + 1}`, one])),
  },
  NAV: { R_R3_C1: '←', R_R3_C2: '↓', R_R3_C3: '↑', R_R3_C4: '→', R_R2_C1: 'home', R_R2_C2: 'pg dn', R_R2_C3: 'pg up', R_R2_C4: 'end', L_R3_C2: '⌃', L_R3_C3: '⌥', L_R3_C4: '⌘', L_R3_C5: '⇧' },
  Calculator: { R_R2_C2: '7', R_R2_C3: '8', R_R2_C4: '9', R_R3_C2: '4', R_R3_C3: '5', R_R3_C4: '6', R_R4_C2: '1', R_R4_C3: '2', R_R4_C4: '3', R_R2_C5: '+', R_R3_C5: '−', R_R4_C5: '=' },
};

export function looks(layer = 'QWERTY'): Record<string, Look> {
  const all = base();
  const own = OWN[layer];
  if (!own) return all;
  const { colour } = LAYERS.find(({ name }) => name === layer)!;
  return Object.fromEntries(Object.entries(all).map(([part, look]) => [part, own[part] || part.endsWith('SURROUND') ? { text: own[part] ?? '', led: colour } : { ...look, isBelow: true }]));
}

const SIDES = { L: 'Left', R: 'Right' } as const;
export function titleOf(part: string): string {
  const side = SIDES[part[0] as 'L' | 'R'];
  const [, r, c] = /_R(\d)_C(\d)/.exec(part) ?? [];
  if (r) return `${side} row ${r}, column ${c}`;
  const rest = part.slice(2);
  if (rest === 'ball') return `${side} trackball`;
  if (rest === 'PANEL') return `${side} wing`;
  if (rest === 'RING') return `${side} ring encoder`;
  if (rest.startsWith('TOP')) return `${side} ${rest.endsWith('UPPER') ? 'upper' : 'lower'} encoder`;
  if (rest.startsWith('DPAD')) return `${side} dpad, ${rest.slice(5).toLowerCase()}`;
  return `${side} ${rest.toLowerCase().replace('_', ' ')}`;
}
