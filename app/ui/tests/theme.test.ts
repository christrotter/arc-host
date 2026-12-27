import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { test } from 'node:test';

import { type Folder, NEEDED, TOKENS, classesIn, nearest, readThemes } from '../src/theme/format.ts';

const at = (path: string) => new URL(`../../../${path}`, import.meta.url);
const style = readFileSync(at('app/ui/src/style.css'), 'utf8');

const folder = (id: string, files: Record<string, string | object>): Folder => ({
  id, isOwn: true, files: Object.fromEntries(Object.entries(files).map(([name, has]) => [name, typeof has === 'string' ? has : JSON.stringify(has)])),
});
const all = Object.fromEntries(NEEDED.map((name) => [name, '#123456']));
const words = (...folders: Folder[]) => readThemes(folders, { classes: classesIn(style) }).problems.map((one) => `${one.isFatal ? 'fatal ' : ''}${one.id}: ${one.words}`);

test('nothing is wrong with the themes that come with the app', () => {
  const ids = readdirSync(at('themes')).filter((id) => statSync(at(`themes/${id}`)).isDirectory());
  const folders = ids.map((id) => {
    const text = (name: string) => (/\.(json|css)$/.test(name) ? readFileSync(at(`themes/${id}/${name}`), 'utf8') : 'there');
    return folder(id, Object.fromEntries(readdirSync(at(`themes/${id}`)).map((name) => [name, text(name)])));
  });
  assert.ok(ids.includes('system'));
  assert.deepEqual(words(...folders), []);
  assert.equal(readThemes(folders).themes.length, ids.length);
});

test('the names that a theme can set are the ones that the style sheet has', () => {
  const root = style.slice(style.indexOf(':root {'), style.indexOf('* {'));
  const set = new Set([...root.matchAll(/^ {2}--([\w-]+):/gm)].map(([, name]) => name!));
  assert.deepEqual([...set, ...NEEDED].sort(), Object.keys(TOKENS).sort());
  // the rest are the app's own: what a led shows, and what a part of the page tells what's in it
  const own = /^(led|light|shown|paint|ink|level|on-level)$/;
  for (const [, name] of style.matchAll(/var\(--([\w-]+)/g)) assert.ok(own.test(name!) || name! in TOKENS, name);
});

test('a theme has what the one it starts from has', () => {
  const base = folder('base', {
    'theme.json': { name: 'Base', board: { pixels: true, legend: 13 }, fonts: { One: 'one.ttf' }, light: { ...all, 'on-accent': 'black' }, dark: all },
    'theme.css': '.main { background: url("a.png") }', 'one.ttf': 'base-font', 'a.png': 'base-picture',
  });
  const like = folder('like', {
    'theme.json': { name: 'Like', from: 'base', board: { legend: 9 }, both: { accent: 'red' }, dark: { line: 'blue' } },
    'theme.css': '.side { background: url(a.png) }', 'a.png': 'own-picture',
  });
  // the order that they're found in doesn't matter
  const { themes, problems } = readThemes([like, base]);
  assert.deepEqual(problems, []);
  const theme = themes.find(({ id }) => id === 'like')!;
  assert.deepEqual([theme.board, theme.fonts], [{ pixels: true, legend: 9 }, { One: 'base-font' }]);
  // what's for both wins over what the other one has only for light
  assert.deepEqual([theme.light.accent, theme.dark.accent, theme.light.line, theme.dark.line], ['red', 'red', '#123456', 'blue']);
  assert.ok(!('on-accent' in theme.light), 'text on another colour is worked out again');
  assert.match(theme.css, /url\("base-picture"\)[^]*url\("own-picture"\)/);
});

test('what is wrong with a theme is said, and what to do', () => {
  const its = (its: object, more = {}) => words(folder('x', { 'theme.json': { name: 'X', light: all, dark: all, ...its }, ...more }));
  assert.deepEqual(its({}), []);
  assert.deepEqual(its({ both: { 'acent': 'red' } }), ['x: "both": there\'s no "acent". Did you mean "accent"?']);
  assert.deepEqual(its({ both: { radius: 4 } }), ['x: "both": "radius" has to be a text, in quotes']);
  assert.deepEqual(its({ fonts: { A: 'a.ttf' } }), ['x: "fonts": there\'s no file "a.ttf" in its folder']);
  assert.deepEqual(its({ board: { legend: 400 } }), ['x: "board": "legend" has to be from 6 to 40']);
  assert.deepEqual(its({ from: 'y' }), ['fatal x: "from" is "y", and there\'s no such theme.']);
  assert.deepEqual(its({ from: 'x' }), ['fatal x: "from" goes round in a circle: x']);
  assert.match(words(folder('x', { 'theme.json': { name: 'X', light: all } })).join(), /^fatal x: it needs "window" in "dark"/);
  assert.match(words(folder('x', { 'theme.json': '{' })).join(), /^fatal x: theme.json isn’t JSON/);
  assert.match(words(folder('x', {})).join(), /^fatal/);
  assert.deepEqual(its({}, { 'theme.css': '/* .old */ .buton:hover { margin: .5em; background: url(https://a.b/c.png) } .main { background: url("no.png") }' }), [
    'x: theme.css: https://a.b/c.png isn\'t loaded. Pictures have to be in the theme\'s folder',
    'x: theme.css: there\'s no file "no.png" in its folder',
    'x: theme.css: nothing has the class "buton". Did you mean "button"?',
  ]);
});

test('one of the user’s own takes the place of one with its name', () => {
  const [app, own] = ['App', 'Own'].map((name) => folder('same', { 'theme.json': { name, light: all, dark: all } })) as [Folder, Folder];
  assert.deepEqual(readThemes([app, own]).themes.map(({ name }) => name), ['Own']);
  assert.equal(nearest('zzzzzz', ['accent']), null);
});
