// Themes are files in `themes/`: this finds them and puts one on the page. What a theme doesn't say is worked out from
// what it does, in the style sheet. `docs/app.md` lists the names that it can set.

export interface Theme {
  /** its file's name */
  id: string;
  name: string;
  board: {
    /** whether the boards are drawn on a grid of big pixels */
    pixels: boolean;
    /** the size of the legends, in points */
    legend: number;
  };
  /** font files in `themes/fonts`, by the family that they're for */
  fonts?: Record<string, string>;
  both?: Record<string, string>;
  light: Record<string, string>;
  dark: Record<string, string>;
}

export type Mode = 'light' | 'dark';

const files = import.meta.glob<Omit<Theme, 'id'>>('../../../themes/*.json', { eager: true, import: 'default' });
const fonts = import.meta.glob<string>('../../../themes/fonts/*.{ttf,otf,woff2}', {
  eager: true,
  import: 'default',
  query: '?url',
});
const nameOf = (path: string) => path.split('/').at(-1)!;

export const THEMES: Theme[] = Object.entries(files)
  .map(([path, theme]) => ({ id: nameOf(path).replace('.json', ''), ...theme }))
  // the plain one first
  .sort((a, b) => Number(b.id === 'system') - Number(a.id === 'system') || a.name.localeCompare(b.name));

const loaded = new Map<string, Promise<unknown>>();

/** Loads what a theme's text is set in. Until it's there, legends can't be measured. */
export function loadFonts({ fonts: wanted = {} }: Theme): Promise<unknown> {
  const load = ([family, file]: [string, string]) => {
    const url = Object.entries(fonts).find(([path]) => nameOf(path) === file)?.[1];
    if (!url) return Promise.resolve();
    let font = loaded.get(family);
    if (!font) {
      const face = new FontFace(family, `url(${url})`);
      document.fonts.add(face);
      font = face.load().catch(() => {});
      loaded.set(family, font);
    }
    return font;
  };
  return Promise.all(Object.entries(wanted).map(load));
}

const lit = window.matchMedia('(prefers-color-scheme: dark)');

export const modeOf = (appearance: 'auto' | Mode = 'auto'): Mode =>
  appearance === 'auto' ? (lit.matches ? 'dark' : 'light') : appearance;

export const onSystemMode = (changed: () => void) => lit.addEventListener('change', changed);

/** Colours to go on with until the keyboard has said what its own are. */
const FIRST_COLOURS = ['#001eff', '#90bdff', '#ffffff'];

/** Puts a theme on the page. */
export function wear(theme: Theme, mode: Mode, keyboards: string[] = FIRST_COLOURS) {
  const root = document.documentElement;
  root.removeAttribute('style');
  root.dataset.mode = mode;
  root.dataset.pixels = String(theme.board.pixels);
  keyboards.forEach((colour, i) => root.style.setProperty(`--keyboard-${i + 1}`, colour));
  const all = { ...theme.both, ...theme[mode] };
  for (const [name, value] of Object.entries(all)) root.style.setProperty(`--${name}`, value);
  // white for as long as it can be read, as macOS has it
  for (const name of ['accent', 'selection']) {
    if (!(`on-${name}` in all)) root.style.setProperty(`--on-${name}`, inkOn(resolved(`var(--${name})`), 0.36));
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
