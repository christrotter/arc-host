// What a palette is: three to five colours with a name, for any theme, light and dark. This reads one and works out every
// colour that the page needs from it, each moved only as far as it takes to be read. It needs no page, so the app, the tests
// and `tools/theme.mjs` all go by the same rules. `docs/themes.md` is the guide.

import type { Names } from './format.ts';

export type Mode = 'light' | 'dark';

/** A palette's own colours. The last two can be left out. */
export type Part = 'base' | 'main' | 'spark' | 'paper' | 'second';
export const PARTS: { part: Part; title: string; words: string; isNeeded: boolean }[] = [
  { part: 'base', title: 'Base', words: 'Tints the backgrounds, the lines and the text', isNeeded: true },
  { part: 'main', title: 'Main', words: 'The main button, sliders and what’s picked', isNeeded: true },
  { part: 'spark', title: 'Spark', words: 'Keys that are changed or pointed at', isNeeded: true },
  { part: 'paper', title: 'Paper', words: 'The background when it’s light, and the text when it’s dark', isNeeded: false },
  { part: 'second', title: 'Second', words: 'What’s picked, if it’s to be another colour than Main', isNeeded: false },
];

export type Colours = Partial<Record<Part, string>> & { base: string; main: string; spark: string };

export interface Palette {
  /** where it's from and its name there: `theme:8-bit/amber`, `app:keyboard`, `yours:mine` */
  key: string;
  name: string;
  /** `#rrggbb`, or `keyboard-1` to `keyboard-3` for the keyboard's own */
  colours: Colours;
  /** colours that are exactly this, whatever would be worked out */
  light: Names;
  dark: Names;
}

/** What goes with a colour of the palette when that's changed, so that an exact one doesn't stay behind. */
const FROM_BASE = [
  'sidebar', 'panel', 'window', 'text', 'secondary', 'faint', 'line', 'field', 'button', 'danger', 'on-danger', 'cap', 'cap-edge',
  'cap-face', 'legend', 'legend-faint', 'shell', 'shell-edge', 'under', 'under-edge', 'face-plate', 'well', 'unlit', 'unlit-edge', 'shine',
];
const FED: Record<Part, string[]> = {
  base: FROM_BASE,
  paper: FROM_BASE,
  main: ['accent', 'on-accent', 'cap-accent'],
  second: ['selection', 'on-selection'],
  spark: ['changed', 'highlight', 'cap-accent', 'cap-highlight'],
};

/** The same palette with another colour in it, or without one that can be left out. */
export function withColour(palette: Palette, part: Part, colour: string | null): Palette {
  const colours = { ...palette.colours };
  if (colour) colours[part] = colour;
  else delete colours[part];
  const gone = new Set([...FED[part], ...(part === 'main' && !palette.colours.second ? FED.second : [])]);
  const left = (names: Names) => Object.fromEntries(Object.entries(names).filter(([name]) => !gone.has(name)));
  return { ...palette, colours, light: left(palette.light), dark: left(palette.dark) };
}

const HEX = /^#[0-9a-f]{6}$/i;
const KEYBOARDS = /^keyboard-([1-3])$/;
export const isColour = (value: unknown): value is string => typeof value === 'string' && (HEX.test(value) || KEYBOARDS.test(value));

/** A palette's colours as they are now, with the keyboard's own in them. */
export function plain(colours: Colours, keyboard: string[]): Colours {
  const own = (colour: string) => {
    const at = KEYBOARDS.exec(colour)?.[1];
    return at ? (keyboard[Number(at) - 1] ?? keyboard[0]!) : colour;
  };
  return Object.fromEntries(Object.entries(colours).map(([part, colour]) => [part, own(colour!)])) as Colours;
}

// ---- colours, as Oklab has them: how light one is and its hue don't depend on each other

interface Tone {
  light: number;
  strong: number;
  hue: number;
}

const toLinear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const fromLinear = (v: number) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
const rgbOf = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
const hexOf = (rgb: number[]) =>
  '#' + rgb.map((v) => Math.round(255 * Math.min(1, Math.max(0, v))).toString(16).padStart(2, '0')).join('');

export function toneOf(hex: string): Tone {
  const [r, g, b] = rgbOf(hex).map(toLinear) as [number, number, number];
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const [a, c] = [1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
  return { light: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, strong: Math.hypot(a, c), hue: Math.atan2(c, a) };
}

function linearOf({ light, strong, hue }: Tone): number[] {
  const [a, b] = [strong * Math.cos(hue), strong * Math.sin(hue)];
  const l = (light + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (light - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (light - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}

/** As a screen can show it: paler if it has to be. */
function hexOfTone(tone: Tone): string {
  let strong = tone.strong;
  while (strong > 0 && linearOf({ ...tone, strong }).some((v) => v < -0.0005 || v > 1.0005)) strong -= 0.004;
  return hexOf(linearOf({ ...tone, strong: Math.max(0, strong) }).map((v) => fromLinear(Math.max(0, v))));
}

const lightness = (hex: string) => {
  const [r, g, b] = rgbOf(hex).map(toLinear) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** How well one can be read on the other, 1 to 21. */
export function contrast(a: string, b: string): number {
  const [dark, light] = [lightness(a), lightness(b)].sort((one, two) => one - two) as [number, number];
  return (light + 0.05) / (dark + 0.05);
}

/** Black or white, whichever can be read better. */
export const inkFor = (hex: string) => (contrast(hex, '#000000') > contrast(hex, '#ffffff') ? '#000000' : '#ffffff');

/** `top` over `under`, and how much of it. */
const over = (top: string, under: string, much: number) => hexOf(rgbOf(top).map((v, i) => v * much + rgbOf(under)[i]! * (1 - much)));

/** The colour itself if it's right, or the nearest one that is: lighter when it's dark, darker when it's light. */
function moved(hex: string, mode: Mode, isRight: (hex: string) => boolean): string {
  if (isRight(hex)) return hex.toLowerCase();
  const tone = toneOf(hex);
  const step = mode === 'dark' ? 0.01 : -0.01;
  for (let light = tone.light + step; light > 0 && light < 1; light += step) {
    const next = hexOfTone({ ...tone, light });
    if (isRight(next)) return next;
  }
  return mode === 'dark' ? '#ffffff' : '#000000';
}

/** About as light as a key without a led is at most. */
const KEY = '#30302e';

/** How much of the second line shows on what's picked. As `.item.on .words` in `style.css` */
const WORDS = 0.8;

/** Every colour that a theme needs, from a palette's few. They're plain ones here, not the keyboard's names. */
export function coloursFor({ base, main, spark, paper, second = main }: Colours, mode: Mode): Names {
  const isDark = mode === 'dark';
  const [ground, sheet] = [toneOf(base), toneOf(paper ?? base)];
  const between = (least: number, value: number, most: number) => Math.min(most, Math.max(least, value));
  const tint = (from: Tone, light: number, most: number) => hexOfTone({ light, strong: Math.min(from.strong, most), hue: from.hue });
  // the page's own: paper when it's light, and as dark as the base when it's dark
  const page = isDark ? between(0.17, ground.light, 0.25) : paper ? between(0.9, sheet.light, 0.97) : 0.95;
  const [under, much] = isDark ? [ground, 0.045] : [sheet, paper ? 0.05 : 0.02];
  const window = tint(under, page, much);
  const sidebar = tint(under, page + (isDark ? 0.04 : -0.035), much * 1.15);
  const panel = tint(under, isDark ? page + 0.07 : Math.min(0.99, page + 0.03), much * 0.8);
  const surfaces = [window, sidebar, panel];
  const onAll = (least: number) => (hex: string) => surfaces.every((one) => contrast(hex, one) >= least);
  const [ink, pale] = isDark ? [sheet, paper ? 0.05 : 0.02] : [ground, 0.03];
  const words = (light: number, least: number) => moved(tint(ink, light, pale), mode, onAll(least));
  const picked = (hex: string) => contrast(over(inkFor(hex), hex, WORDS), hex) >= 4.5 && onAll(1.5)(hex);
  const [accent, selection] = [moved(main, mode, onAll(3)), moved(second, mode, picked)];
  const danger = moved('#d63a31', mode, onAll(4.5));
  return {
    window, sidebar, panel,
    text: words(isDark ? 0.93 : 0.22, 7),
    secondary: words(isDark ? 0.74 : 0.46, 4.5),
    faint: words(isDark ? 0.58 : 0.6, 3),
    line: moved(tint(ground, isDark ? 0.45 : 0.72, 0.06), mode, (hex) => contrast(hex, window) >= 1.6),
    accent, 'on-accent': inkFor(accent),
    selection, 'on-selection': inkFor(selection),
    // it's seen on a key, which is dark in every look
    changed: moved(spark, 'dark', (hex) => contrast(hex, KEY) >= 3),
    highlight: moved(spark, mode, onAll(3)),
    danger, 'on-danger': inkFor(danger),
  };
}

/** Colours out of any text, such as an address of a palette on the web: which is what goes by how light and strong each is. */
export function coloursIn(text: string): Colours | null {
  const found = [...text.matchAll(/(?<![0-9a-z])#?([0-9a-f]{6}|(?<=#)[0-9a-f]{3})(?![0-9a-z])/gi)].map(([, one]) => one!.toLowerCase());
  const all = [...new Set(found.map((one) => '#' + (one.length === 3 ? [...one].map((v) => v + v).join('') : one)))].slice(0, 5);
  if (all.length < 3) return null;
  const take = (best: (a: Tone, b: Tone) => number) => {
    const [first] = [...all].sort((a, b) => best(toneOf(a), toneOf(b)));
    return all.splice(all.indexOf(first!), 1)[0]!;
  };
  const isPaper = all.length > 3 && all.some((one) => toneOf(one).light > 0.85);
  const paper = isPaper ? take((a, b) => b.light - a.light) : undefined;
  const base = take((a, b) => a.light - b.light);
  const main = take((a, b) => b.strong - a.strong);
  const [spark, second] = all as [string, string?];
  return { base, main, spark, ...(paper && { paper }), ...(second && { second }) };
}
