// What a theme is: a folder with `theme.json`, and if it needs them `theme.css`, fonts and pictures. This reads one and says
// what's wrong with it, without a page, so that the app, the tests and `tools/theme.mjs` all go by the same rules.
// `docs/themes.md` is the guide to making one, and `themes/theme.schema.json` lists every name that it can set.

import schema from '../../../../themes/theme.schema.json' with { type: 'json' };

export type Mode = 'light' | 'dark';
export const MODES: Mode[] = ['light', 'dark'];

/** A theme's folder: the text of `theme.json` and `theme.css`, and for any other file an address that the page can load. */
export interface Folder {
  id: string;
  /** the user's own, not one that comes with the app */
  isOwn: boolean;
  files: Record<string, string>;
}

type Names = Record<string, string>;

/** What `theme.json` has. */
interface Written {
  name: string;
  from?: string;
  board?: { pixels?: boolean; legend?: number };
  fonts?: Names;
  both?: Names;
  light?: Names;
  dark?: Names;
}

/** A theme that can be worn, with all that it takes from the one it starts from. */
export interface Theme {
  id: string;
  name: string;
  isOwn: boolean;
  board: {
    /** whether the boards are drawn on a grid of big pixels */
    pixels: boolean;
    /** the size of the legends, in points */
    legend: number;
  };
  /** where the fonts are, by the family that they're for */
  fonts: Names;
  light: Names;
  dark: Names;
  /** style rules, over the app's own */
  css: string;
}

export interface Problem {
  id: string;
  words: string;
  /** it can't be worn like this */
  isFatal: boolean;
}

interface About {
  description: string;
  format?: string;
}

/** Every name that a theme can set, with what it is. */
export const TOKENS: Record<string, About> = schema.$defs.names.properties;
/** Those that nothing can be worked out for. */
export const NEEDED: string[] = schema.$defs.names['x-needed'];
const KEYS = Object.keys(schema.properties);
const BOARD = schema.properties.board.properties;

/** What's written on a colour goes with that colour. */
const ON: Names = { 'on-accent': 'accent', 'on-selection': 'selection' };

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

/** `url(…)` in a style sheet, with or without quotes. */
const URLS = /url\(\s*(?:"([^"]*)"|'([^']*)'|([^)"']*?))\s*\)/g;
const withoutComments = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '');

/** What was meant, if it differs in no more than two letters, and in less than half of a short word. */
export function nearest(word: string, all: string[]): string | null {
  const far = (a: string, b: string) => {
    let row = Array.from({ length: b.length + 1 }, (_, i) => i);
    for (let i = 1; i <= a.length; i++) {
      const next = [i];
      for (let j = 1; j <= b.length; j++) next.push(Math.min(row[j]! + 1, next[j - 1]! + 1, row[j - 1]! + Number(a[i - 1] !== b[j - 1])));
      row = next;
    }
    return row[b.length]!;
  };
  const [best] = all.map((one) => [far(word, one), one] as const).sort((a, b) => a[0] - b[0]);
  return best && best[0] <= Math.min(2, word.length / 2) ? best[1] : null;
}

const orDidYouMean = (word: string, all: string[]) => {
  const near = nearest(word, all);
  return near ? ` Did you mean "${near}"?` : '';
};

export interface Checks {
  /** whether CSS takes this as a colour, for whoever can ask it */
  isColour?(value: string): boolean;
  /** the class names that the app has */
  classes?: Set<string>;
}

/** The class names in a style sheet's selectors. */
export function classesIn(css: string): Set<string> {
  const selectors = withoutComments(css).replace(URLS, '').replace(/"[^"]*"|'[^']*'/g, '').replace(/[:\w-]+\s*:\s[^;{}]*(?=[;}])/g, '');
  return new Set([...selectors.matchAll(/\.(-?[a-z_][\w-]*)/gi)].map(([, name]) => name!));
}

/** Reads what's in the folders. A theme with a fatal problem isn't among the themes. */
export function readThemes(folders: Folder[], checks: Checks = {}): { themes: Theme[]; problems: Problem[] } {
  const problems: Problem[] = [];
  const written = new Map<string, { folder: Folder; its: Written }>();
  for (const folder of folders) {
    const its = readOne(folder, checks, (words, isFatal = false) => problems.push({ id: folder.id, words, isFatal }));
    // the user's own come later, and go before the app's with the same name
    if (its) written.set(folder.id, { folder, its });
    else written.delete(folder.id);
  }
  const themes: Theme[] = [];
  for (const [id, { folder, its }] of written) {
    const fatal = (words: string) => problems.push({ id, words, isFatal: true });
    // from the one that everything starts from to this one
    const chain = [{ folder, its }];
    let [from, isWhole] = [its.from, true];
    while (from !== undefined) {
      const next = written.get(from);
      if (!next || chain.some((one) => one.folder.id === from)) {
        fatal(next ? `"from" goes round in a circle: ${from}` : `"from" is "${from}", and there's no such theme.${orDidYouMean(from, [...written.keys()].filter((one) => one !== id))}`);
        isWhole = false;
        break;
      }
      chain.unshift(next);
      from = next.its.from;
    }
    if (!isWhole) continue;
    const theme: Theme = { id, name: its.name, isOwn: folder.isOwn, board: { pixels: false, legend: 11 }, fonts: {}, light: {}, dark: {}, css: '' };
    for (const one of chain) {
      Object.assign(theme.board, one.its.board);
      for (const [family, file] of Object.entries(one.its.fonts ?? {})) theme.fonts[family] = one.folder.files[file] ?? '';
      for (const mode of MODES) {
        const own = { ...one.its.both, ...one.its[mode] };
        for (const [on, under] of Object.entries(ON)) if (under in own && !(on in own)) delete theme[mode][on];
        Object.assign(theme[mode], own);
      }
      theme.css += withFiles(one.folder);
    }
    const missing = MODES.flatMap((mode) => NEEDED.filter((name) => !(name in theme[mode])).map((name) => `"${name}" in "${mode}"`));
    if (missing.length > 0) fatal(`it needs ${missing.join(', ')}. Set them, or start from another theme with "from"`);
    else themes.push(theme);
  }
  return { themes, problems };
}

/** The style sheet, with the addresses of the theme's own files in it. */
function withFiles({ files }: Folder): string {
  return (files['theme.css'] ?? '').replace(URLS, (all, ...found: string[]) => {
    const name = found.slice(0, 3).find((one) => one !== undefined)!.replace(/^\.\//, '');
    return files[name] ? `url("${files[name]}")` : all;
  }) + '\n';
}

function readOne({ files }: Folder, checks: Checks, say: (words: string, isFatal?: boolean) => void): Written | null {
  const text = files['theme.json'];
  if (text === undefined) return say('there’s no theme.json in its folder', true), null;
  let its: unknown;
  try {
    its = JSON.parse(text);
  } catch (why) {
    return say(`theme.json isn’t JSON: ${why instanceof Error ? why.message : why}`, true), null;
  }
  if (!isObject(its) || typeof its.name !== 'string' || !its.name.trim()) return say('theme.json needs a "name", which is what the app calls it', true), null;

  const known: Record<string, unknown> = { name: its.name };
  for (const [key, value] of Object.entries(its)) {
    if (key === '$schema' || key === 'name') continue;
    if (!KEYS.includes(key)) say(`theme.json: there's no "${key}".${orDidYouMean(key, KEYS)}`);
    else if (key === 'from' || key === 'about') {
      if (typeof value === 'string') known[key] = value;
      else say(`theme.json: "${key}" has to be a text`);
    } else if (!isObject(value)) say(`theme.json: "${key}" has to be a list of names, in { }`);
    else known[key] = key === 'board' ? board(value, say) : names(key, value, files, checks, say);
  }
  checkCss(files, checks, say);
  return known as unknown as Written;
}

function board(value: Record<string, unknown>, say: (words: string) => void) {
  const kept: Record<string, unknown> = {};
  for (const [name, one] of Object.entries(value)) {
    if (!(name in BOARD)) say(`"board": there's no "${name}".${orDidYouMean(name, Object.keys(BOARD))}`);
    else if (typeof one !== BOARD[name as keyof typeof BOARD].type) say(`"board": "${name}" has to be a ${BOARD[name as keyof typeof BOARD].type}`);
    else if (name === 'legend' && !((one as number) >= 6 && (one as number) <= 40)) say('"board": "legend" has to be from 6 to 40');
    else kept[name] = one;
  }
  return kept;
}

function names(key: string, value: Record<string, unknown>, files: Names, checks: Checks, say: (words: string) => void): Names {
  const kept: Names = {};
  for (const [name, one] of Object.entries(value)) {
    if (typeof one !== 'string') say(`"${key}": "${name}" has to be a text, in quotes`);
    else if (key === 'fonts') {
      if (one in files) kept[name] = one;
      else say(`"fonts": there's no file "${one}" in its folder`);
    } else if (!(name in TOKENS)) say(`"${key}": there's no "${name}".${orDidYouMean(name, Object.keys(TOKENS))}`);
    else if (TOKENS[name]!.format === 'color' && checks.isColour && !checks.isColour(one)) say(`"${key}": "${name}" isn't a colour: ${one}`);
    else kept[name] = one;
  }
  return kept;
}

function checkCss(files: Names, { classes }: Checks, say: (words: string) => void) {
  const css = withoutComments(files['theme.css'] ?? '');
  if (/@import/i.test(css)) say('theme.css: @import does nothing. It has to be all in this file');
  if (/@font-face/i.test(css)) say('theme.css: name the fonts in "fonts" in theme.json, not with @font-face');
  for (const [, ...found] of css.matchAll(URLS)) {
    const name = found.find((one) => one !== undefined)!.replace(/^\.\//, '');
    if (/^(https?:)?\/\//i.test(name)) say(`theme.css: ${name} isn't loaded. Pictures have to be in the theme's folder`);
    else if (!/^(data:|#)/.test(name) && !files[name]) say(`theme.css: there's no file "${name}" in its folder`);
  }
  if (classes) for (const name of classesIn(css)) if (!classes.has(name)) say(`theme.css: nothing has the class "${name}".${orDidYouMean(name, [...classes])}`);
}
