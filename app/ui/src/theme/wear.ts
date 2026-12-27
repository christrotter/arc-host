// Finds the themes and palettes, the app's in `themes/` and `palettes/` and the user's own, and puts one of each on the page.
// What neither says is worked out from what they do, in the style sheet.

import type { AppSettings } from '../types.ts';
import { type Folder, type Mode, type Names, type Palette, type Read, type Theme, classesIn, fileOf, namesFor, readThemes } from './format.ts';
import { plain } from './palette.ts';
import style from '../style.css?raw';

const texts = {
  ...import.meta.glob<string>('../../../../themes/*/theme.json', { eager: true, import: 'default', query: '?raw' }),
  ...import.meta.glob<string>('../../../../themes/*/theme.css', { eager: true, import: 'default', query: '?raw' }),
};
const others = import.meta.glob<string>('../../../../themes/*/*.{ttf,otf,woff2,png,jpg,gif,webp,svg}', { eager: true, import: 'default', query: '?url' });

const palettes = import.meta.glob<string>('../../../../palettes/*.json', { eager: true, import: 'default', query: '?raw' });

function folders(): Folder[] {
  const all = new Map<string, Folder>();
  for (const [path, file] of Object.entries({ ...texts, ...others })) {
    const [id, name] = path.split('/').slice(-2) as [string, string];
    if (!all.has(id)) all.set(id, { id, isOwn: false, files: {} });
    all.get(id)!.files[name] = file;
  }
  return [...all.values()];
}

const FOLDERS = folders();
const PALETTES: Names = Object.fromEntries(Object.entries(palettes).map(([path, text]) => [path.split('/').at(-1)!.replace('.json', ''), text]));
const checks = { isColour: (value: string) => CSS.supports('color', value), classes: classesIn(style) };

export type Themes = Read;

/** The app's themes and palettes with the user's own. A theme of theirs with the same folder name takes the place of the app's. */
export function themesWith(own: { themes: Folder[]; palettes: Names } | null, before: Themes | null = null): Themes {
  const { themes, palettes, problems } = readThemes([...FOLDERS, ...(own?.themes ?? [])], checks, { app: PALETTES, yours: own?.palettes ?? {} });
  // one that's being worked on stays as it was while there's a mistake in it
  const isBroken = (id: string) => problems.some((one) => one.id === id && one.isFatal);
  for (const old of before?.themes ?? []) if (isBroken(old.id) && !themes.some(({ id }) => id === old.id)) themes.push(old);
  for (const old of before?.palettes ?? []) {
    const [from, id] = old.key.split(/[:/]/) as [string, string];
    const isWrong = problems.some((one) => one.id === (from === 'theme' ? id : fileOf(id)));
    if (isWrong && !palettes.some(({ key }) => key === old.key)) palettes.push(old);
  }
  themes.sort((a, b) => Number(b.id === 'system') - Number(a.id === 'system') || a.name.localeCompare(b.name));
  // two that are called the same can still be told apart
  const count = (name: string) => themes.filter((one) => one.name === name).length;
  const named = themes.map((one) => (count(one.name) > 1 ? { ...one, name: `${one.name} (${one.isOwn ? 'yours' : one.id})` } : one));
  return { themes: named, palettes, problems };
}

/** What was a theme before there were palettes, and is one of them now. */
const [OLD_THEME, ITS_LOOK, ITS_PALETTE] = ['keyboard-palette', '8-bit', 'app:keyboard'];

/** The theme that the user has picked, and the palette that they've picked for it. */
export function pickedOf({ themes, palettes }: Themes, app: AppSettings = {}): { theme: Theme; palette: Palette } {
  const isOld = app.theme === OLD_THEME && !themes.some(({ id }) => id === OLD_THEME);
  const wanted = isOld ? ITS_LOOK : app.theme;
  const theme = themes.find(({ id }) => id === wanted) ?? themes[0]!;
  const key = app.palettes?.[theme.id] ?? (isOld ? ITS_PALETTE : undefined);
  const palette = palettes.find((one) => one.key === key) ?? palettes.find((one) => one.key === theme.palettes[0])!;
  return { theme, palette };
}

/** The fonts that are on the page: where from, by family. */
const loaded = new Map<string, { url: string; face: FontFace; done: Promise<unknown> }>();

/** What a data address has. The page may not load a font from one, so its bytes are given. */
const bytesOf = (url: string) => Uint8Array.from(atob(url.slice(url.indexOf(',') + 1)), (letter) => letter.charCodeAt(0));

/** Loads what a theme's text is set in. */
export function loadFonts({ fonts }: Theme): Promise<unknown> {
  const load = ([family, url]: [string, string]) => {
    const before = loaded.get(family);
    if (before?.url === url) return before.done;
    // for every weight, so a font that has them uses its own, and one that hasn't isn't made bold by smearing it
    const face = new FontFace(family, url.startsWith('data:') ? bytesOf(url) : `url("${url}")`, { weight: '1 1000' });
    const done = face.load().then(() => {
      // two themes can have another font under the same name
      if (before) document.fonts.delete(before.face);
      document.fonts.add(face);
    }, () => {});
    loaded.set(family, { url, face, done });
    return done;
  };
  return Promise.all(Object.entries(fonts).map(load));
}

const lit = window.matchMedia('(prefers-color-scheme: dark)');

export const modeOf = (appearance: 'auto' | Mode = 'auto'): Mode =>
  appearance === 'auto' ? (lit.matches ? 'dark' : 'light') : appearance;

export const onSystemMode = (changed: () => void) => lit.addEventListener('change', changed);

/** Colours to go on with until the keyboard has said what its own are. */
export const FIRST_COLOURS = ['#001eff', '#90bdff', '#ffffff'];

/** Its names, then its own rules. */
const [names, rules] = [new CSSStyleSheet(), new CSSStyleSheet()];

/** Puts a theme on the page, in a palette's colours. */
/** What the window hears once the page has another look, for what a style sheet doesn't reach. */
export const WORN = 'worn';

export function wear(theme: Theme, palette: Palette, mode: Mode, keyboards: string[] = FIRST_COLOURS) {
  document.adoptedStyleSheets = [names, rules];
  // on both, as in a scope a rule is only for what's in it
  for (const one of [document.documentElement, document.body]) one.dataset.mode = mode;
  names.replaceSync(':root {}');
  const { style: root } = names.cssRules[0] as CSSStyleRule;
  keyboards.forEach((colour, i) => root.setProperty(`--keyboard-${i + 1}`, colour));
  for (const [part, colour] of Object.entries(plain(palette.colours, keyboards))) root.setProperty(`--${part}`, colour);
  const all = namesFor(theme, palette, mode, keyboards);
  for (const [name, value] of Object.entries(all)) root.setProperty(`--${name}`, value);
  // for all but the picture of the boards. A WebKit from before 2024 has no scopes
  rules.replaceSync('CSSScopeRule' in window ? `@scope (:root) to (.board svg) {\n${theme.css}\n}` : theme.css);
  // white for as long as it can be read, as macOS has it
  for (const name of ['accent', 'selection']) {
    if (!(`on-${name}` in all)) root.setProperty(`--on-${name}`, inkOn(resolved(`var(--${name})`), 0.36));
  }
  window.dispatchEvent(new Event(WORN));
}

/** A colour that the style sheet works out, as red, green and blue from 0 to 1. */
function resolved(colour: string): number[] {
  const probe = document.createElement('i');
  probe.style.color = `color-mix(in srgb, ${colour}, ${colour})`;
  document.body.append(probe);
  const found = getComputedStyle(probe).color;
  probe.remove();
  const numbers = found.match(/-?[\d.]+(e-?\d+)?/g)?.map(Number) ?? [];
  return found.startsWith('rgb') ? numbers.map((n) => n / 255) : numbers.slice(0, 3);
}

/** Black or white, whichever can be read better: that's black from `most` on, by how light the colour is. */
function inkOn(colour: number[], most = 0.18): string {
  const [red, green, blue] = colour.map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * red! + 0.7152 * green! + 0.0722 * blue! > most ? '#000000' : '#ffffff';
}

const hexOf = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);

/** The same for a led's colour. */
export const inkOnHex = (hex: string) => inkOn(hexOf(hex));
