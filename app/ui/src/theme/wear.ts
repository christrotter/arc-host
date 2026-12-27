// Finds the themes, the app's in `themes/` and the user's own, and puts one on the page. What a theme doesn't say is worked
// out from what it does, in the style sheet.

import { forgetFonts } from '../board/measure.ts';
import { type Folder, type Mode, type Problem, type Theme, classesIn, readThemes } from './format.ts';
import style from '../style.css?raw';

const texts = {
  ...import.meta.glob<string>('../../../../themes/*/theme.json', { eager: true, import: 'default', query: '?raw' }),
  ...import.meta.glob<string>('../../../../themes/*/theme.css', { eager: true, import: 'default', query: '?raw' }),
};
const others = import.meta.glob<string>('../../../../themes/*/*.{ttf,otf,woff2,png,jpg,gif,webp,svg}', { eager: true, import: 'default', query: '?url' });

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
const checks = { isColour: (value: string) => CSS.supports('color', value), classes: classesIn(style) };

export interface Themes {
  themes: Theme[];
  problems: Problem[];
}

/** The app's themes with the user's own. One of theirs with the same folder name takes the place of the app's. */
export function themesWith(own: Folder[], before: Theme[] = []): Themes {
  const { themes, problems } = readThemes([...FOLDERS, ...own], checks);
  // one that's being worked on stays as it was while there's a mistake in it
  const isBroken = (id: string) => problems.some((one) => one.id === id && one.isFatal);
  for (const old of before) if (isBroken(old.id) && !themes.some(({ id }) => id === old.id)) themes.push(old);
  themes.sort((a, b) => Number(b.id === 'system') - Number(a.id === 'system') || a.name.localeCompare(b.name));
  // two that are called the same can still be told apart
  const count = (name: string) => themes.filter((one) => one.name === name).length;
  const named = themes.map((one) => (count(one.name) > 1 ? { ...one, name: `${one.name} (${one.isOwn ? 'yours' : one.id})` } : one));
  return { themes: named, problems };
}

/** The fonts that are on the page: where from, by family. */
const loaded = new Map<string, { url: string; face: FontFace; done: Promise<unknown> }>();

/** What a data address has. The page may not load a font from one, so its bytes are given. */
const bytesOf = (url: string) => Uint8Array.from(atob(url.slice(url.indexOf(',') + 1)), (letter) => letter.charCodeAt(0));

/** Loads what a theme's text is set in. Until it's there, legends can't be measured. */
export function loadFonts({ fonts }: Theme): Promise<unknown> {
  const load = ([family, url]: [string, string]) => {
    const before = loaded.get(family);
    if (before?.url === url) return before.done;
    const face = new FontFace(family, url.startsWith('data:') ? bytesOf(url) : `url("${url}")`);
    const done = face.load().then(() => {
      // two themes can have another font under the same name
      if (before) document.fonts.delete(before.face);
      document.fonts.add(face);
      forgetFonts();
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
const FIRST_COLOURS = ['#001eff', '#90bdff', '#ffffff'];

/** Its names, then its own rules. */
const [names, rules] = [new CSSStyleSheet(), new CSSStyleSheet()];

/** Puts a theme on the page. */
export function wear(theme: Theme, mode: Mode, keyboards: string[] = FIRST_COLOURS) {
  document.adoptedStyleSheets = [names, rules];
  document.documentElement.dataset.mode = mode;
  names.replaceSync(':root {}');
  const { style: root } = names.cssRules[0] as CSSStyleRule;
  keyboards.forEach((colour, i) => root.setProperty(`--keyboard-${i + 1}`, colour));
  for (const [name, value] of Object.entries(theme[mode])) root.setProperty(`--${name}`, value);
  rules.replaceSync(theme.css);
  // white for as long as it can be read, as macOS has it
  for (const name of ['accent', 'selection']) {
    if (!(`on-${name}` in theme[mode])) root.setProperty(`--on-${name}`, inkOn(resolved(`var(--${name})`), 0.36));
  }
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
