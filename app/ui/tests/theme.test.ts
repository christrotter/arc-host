import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { test } from 'node:test';

import { type Folder, NEEDED, TOKENS, classesIn, fixedColours, namesFor, nearest, paletteOf, readThemes, textOf } from '../src/theme/format.ts';
import { type Colours, coloursFor, coloursIn, contrast, inkFor, plain, withColour } from '../src/theme/palette.ts';

const at = (path: string) => new URL(`../../../${path}`, import.meta.url);
const style = readFileSync(at('app/ui/src/style.css'), 'utf8');
const boards = readFileSync(at('app/ui/src/board/board.css'), 'utf8');

const folder = (id: string, files: Record<string, string | object>): Folder => ({
  id, isOwn: true, files: Object.fromEntries(Object.entries(files).map(([name, has]) => [name, typeof has === 'string' ? has : JSON.stringify(has)])),
});
const three = { base: '#1b3a2f', main: '#c8963e', spark: '#a4312a' };
const palettes = { one: { name: 'One', ...three } };
const words = (...folders: Folder[]) => readThemes(folders, { classes: classesIn(style) }).problems.map((one) => `${one.isFatal ? 'fatal ' : ''}${one.id}: ${one.words}`);

test('nothing is wrong with the themes that come with the app', () => {
  const ids = readdirSync(at('themes')).filter((id) => statSync(at(`themes/${id}`)).isDirectory());
  const folders = ids.map((id) => {
    const text = (name: string) => (/\.(json|css)$/.test(name) ? readFileSync(at(`themes/${id}/${name}`), 'utf8') : 'there');
    return folder(id, Object.fromEntries(readdirSync(at(`themes/${id}`)).map((name) => [name, text(name)])));
  });
  assert.ok(ids.includes('system'));
  const files = readdirSync(at('palettes')).map((name) => [name.replace('.json', ''), readFileSync(at(`palettes/${name}`), 'utf8')]);
  const { themes, palettes, problems } = readThemes(folders, { classes: classesIn(style) }, { app: Object.fromEntries(files) });
  assert.deepEqual(problems, []);
  assert.equal(themes.length, ids.length);
  assert.ok(palettes.some(({ key }) => key === 'app:keyboard'));
});

test('the names that a theme can set are the ones that the style sheet has', () => {
  const root = style.slice(style.indexOf(':root {'), style.indexOf('* {'));
  const set = new Set([...root.matchAll(/^ {2}--([\w-]+):/gm)].map(([, name]) => name!));
  assert.deepEqual([...set, ...NEEDED].sort(), Object.keys(TOKENS).sort());
  // the rest are the app's own: what a led shows, what a part of the page tells what's in it, and a graph's lines
  const own = /^(series-\d|led|light|shown|paint|ink|level|on-level|wide)$/;
  for (const [, name] of style.matchAll(/var\(--([\w-]+)/g)) assert.ok(own.test(name!) || name! in TOKENS, name);
});

test('the picture of the boards has colours of its own', () => {
  const start = boards.slice(0, boards.indexOf('.board path'));
  const set = [...start.matchAll(/^ {2}--([\w-]+): .*;$/gm)];
  assert.ok(set.length > 20 && set.every(([line]) => line.endsWith(' !important;')), 'nothing that a theme sets round it gets in');
  // what the led shows, and what the board's own rules work out from that
  const names = new Set([...set.map(([, name]) => name!), 'led', 'shown', 'paint', 'ink']);
  for (const [, name] of boards.matchAll(/var\(--([\w-]+)/g)) assert.ok(names.has(name!), name);
  // they're System's own
  const { light, dark } = JSON.parse(readFileSync(at('themes/system/theme.json'), 'utf8')).palettes.macos;
  const [inLight, inDark] = start.split(':root[data-mode') as [string, string];
  for (const name of ['window', 'text', 'line']) {
    assert.ok(inLight.includes(`--${name}: ${light[name]} !`) && inDark.includes(`--${name}: ${dark[name]} !`), name);
  }
});

test('a palette gives every colour that a theme needs', () => {
  for (const mode of ['light', 'dark'] as const) {
    const names = coloursFor(three, mode);
    for (const name of NEEDED) assert.ok(name in names, name);
    for (const name of Object.keys(names)) assert.equal(TOKENS[name]?.format, 'color', name);
  }
});

test('whatever the colours are, they can be read', () => {
  // the same ones each time
  let seed = 7;
  const colour = () => '#' + ((seed = (seed * 48271) % 2147483647) % 0x1000000).toString(16).padStart(6, '0');
  const same = (one: string): Colours => ({ base: one, main: one, spark: one, paper: one, second: one });
  const all: Colours[] = ['#000000', '#ffffff', '#808080', '#ffff00', '#0000ff', '#ff0000'].map(same);
  for (let i = 0; i < 600; i++) {
    all.push({ base: colour(), main: colour(), spark: colour(), ...(i % 2 && { paper: colour() }), ...(i % 3 && { second: colour() }) });
  }
  const mixed = (a: string, b: string, much: number) => '#' + [1, 3, 5].map((i) =>
    Math.round(parseInt(a.slice(i, i + 2), 16) * much + parseInt(b.slice(i, i + 2), 16) * (1 - much)).toString(16).padStart(2, '0')).join('');
  for (const colours of all) {
    for (const mode of ['light', 'dark'] as const) {
      const names = coloursFor(colours, mode) as Record<string, string>;
      const right = (over: string, under: string, least: number) =>
        assert.ok(contrast(over, under) >= least - 0.05, `${over} on ${under} needs ${least}: ${JSON.stringify(colours)}, ${mode}`);
      for (const under of [names.window!, names.sidebar!, names.panel!]) {
        for (const [name, least] of [['text', 7], ['secondary', 4.5], ['danger', 4.5], ['faint', 3], ['accent', 3]] as const) right(names[name]!, under, least);
      }
      for (const name of ['accent', 'selection', 'danger']) right(names[`on-${name}`]!, names[name]!, 4.5);
      // the second line of what's picked is a little see-through
      right(mixed(names['on-selection']!, names.selection!, 0.8), names.selection!, 4.5);
      assert.equal(contrast(names.window!, '#000000') > contrast(names.window!, '#ffffff'), mode === 'light');
    }
  }
});

test('a colour that can be read stays as it is', () => {
  assert.equal(coloursFor(three, 'dark').accent, three.main);
  assert.equal(coloursFor({ ...three, second: '#7a1f1f' }, 'light').selection, '#7a1f1f');
  assert.equal(inkFor('#ffff00'), '#000000');
});

test('what is set goes over what is worked out: the theme, then the palette', () => {
  const its = { name: 'X', both: { line: 'var(--accent)', accent: 'var(--spark)' }, palettes: { a: { name: 'A', ...three, dark: { line: 'red', selection: 'pink' } } } };
  const { themes: [theme], palettes: [palette] } = readThemes([folder('x', { 'theme.json': its })]);
  const [light, dark] = (['light', 'dark'] as const).map((mode) => namesFor(theme!, palette!, mode, []));
  assert.deepEqual([light!.line, dark!.line, light!.accent], ['var(--accent)', 'red', 'var(--spark)']);
  assert.ok(!('on-accent' in light!) && 'on-selection' in light! && !('on-selection' in dark!), 'text on another colour is worked out again');
});

test('changing a colour takes what was exact with it, and nothing else', () => {
  const palette = { key: 'yours:a', name: 'A', colours: three, light: { window: 'red', accent: 'red', selection: 'red', line: 'red' }, dark: {} };
  assert.deepEqual(withColour(palette, 'main', '#111111'), { ...palette, colours: { ...three, main: '#111111' }, light: { window: 'red', line: 'red' } });
  assert.deepEqual(withColour({ ...palette, colours: { ...three, paper: '#ffffff' } }, 'paper', null).colours, three);
  // it's the same after it was written and read
  assert.deepEqual(paletteOf(palette.key, JSON.parse(textOf(palette)), {}, assert.fail), palette);
});

test('the keyboard’s own colours are in a palette by their numbers', () => {
  assert.deepEqual(plain({ base: 'keyboard-1', main: 'keyboard-3', spark: '#123456' }, ['#aaaaaa', '#bbbbbb', '#cccccc']), { base: '#aaaaaa', main: '#cccccc', spark: '#123456' });
});

test('colours are found in any text', () => {
  assert.deepEqual(coloursIn('https://a.b/264653-e76f51-f4f1de-2a9d8f'), { base: '#264653', main: '#e76f51', spark: '#2a9d8f', paper: '#f4f1de' });
  assert.deepEqual(coloursIn('#123, #f00 and #ABCDEF'), { base: '#112233', main: '#ff0000', spark: '#abcdef' });
  assert.equal(coloursIn('#112233 #112233 #445566'), null);
  assert.equal(coloursIn('no colours at all'), null);
});

test('a theme has what the one it starts from has', () => {
  const base = folder('base', {
    'theme.json': { name: 'Base', fonts: { One: 'one.ttf' }, light: { field: 'var(--base)' }, palettes },
    'theme.css': '.main { background: url("a.png") }', 'one.ttf': 'base-font', 'a.png': 'base-picture',
  });
  const like = folder('like', {
    'theme.json': { name: 'Like', from: 'base', both: { field: 'var(--main)' }, dark: { line: 'var(--spark)' }, palettes: { two: palettes.one } },
    'theme.css': '.side { background: url(a.png) }', 'a.png': 'own-picture',
  });
  // the order that they're found in doesn't matter
  const { themes, problems } = readThemes([like, base]);
  assert.deepEqual(problems, []);
  const theme = themes.find(({ id }) => id === 'like')!;
  assert.deepEqual(theme.fonts, { One: 'base-font' });
  // what's for both wins over what the other one has only for light
  assert.deepEqual([theme.light.field, theme.dark.field, theme.light.line, theme.dark.line], ['var(--main)', 'var(--main)', undefined, 'var(--spark)']);
  assert.deepEqual(theme.palettes, ['theme:like/two', 'theme:base/one']);
  assert.match(theme.css, /url\("base-picture"\)[^]*url\("own-picture"\)/);
});

test('what is wrong with a theme is said, and what to do', () => {
  const its = (its: object, more = {}) => words(folder('x', { 'theme.json': { name: 'X', palettes, ...its }, ...more }));
  assert.deepEqual(its({}), []);
  assert.deepEqual(its({ both: { 'acent': 'var(--x)' } }), ['x: "both": there\'s no "acent". Did you mean "accent"?']);
  assert.deepEqual(its({ both: { radius: 4 } }), ['x: "both": "radius" has to be a text, in quotes']);
  assert.deepEqual(its({ fonts: { A: 'a.ttf' } }), ['x: "fonts": there\'s no file "a.ttf" in its folder']);
  assert.deepEqual(its({ trim: {}, board: {}, both: { shell: 'var(--main)' } }), ['x: theme.json: there\'s no "trim". Did you mean "from"?', 'x: theme.json: there\'s no "board".', 'x: "both": there\'s no "shell".'], 'the boards are no theme\'s');
  assert.deepEqual(its({ from: 'y' }), ['fatal x: "from" is "y", and there\'s no such theme.']);
  assert.deepEqual(its({ from: 'x' }), ['fatal x: "from" goes round in a circle: x']);
  assert.match(its({ both: { accent: 'red' } }).join(), /^x: "both": "accent" is a colour, so it goes in a palette/);
  assert.match(words(folder('x', { 'theme.json': { name: 'X' } })).join(), /^fatal x: it needs a palette/);
  const inPalette = (its: object) => words(folder('x', { 'theme.json': { name: 'X', palettes: { ...palettes, a: { name: 'A', ...three, ...its } } } }));
  assert.deepEqual(inPalette({ main: undefined }), ['x: "palettes": "a": it needs "main"']);
  assert.deepEqual(inPalette({ paper: 'white' }), ['x: "palettes": "a": "paper" has to be a colour such as "#1f3d36"']);
  assert.deepEqual(inPalette({ sparc: '#111111' }), ['x: "palettes": "a": there\'s no "sparc". Did you mean "spark"?']);
  assert.deepEqual(inPalette({ light: { radius: '3px' } }), ['x: "palettes": "a": "light": "radius" isn\'t a colour, so it goes in a theme']);
  const { palettes: [mine], problems } = readThemes([], {}, { app: { bad: '{' }, yours: { mine: JSON.stringify(palettes.one) } });
  assert.deepEqual([mine!.key, problems[0]!.id, problems[0]!.isFatal], ['yours:mine', 'palettes/bad.json', true]);
  assert.match(words(folder('x', { 'theme.json': '{' })).join(), /^fatal x: theme.json isn’t JSON/);
  assert.match(words(folder('x', {})).join(), /^fatal/);
  assert.deepEqual(its({}, { 'theme.css': '/* .old */ .buton:hover { margin: .5em; background: url(https://a.b/c.png) } .main { background: url("no.png") }' }), [
    'x: theme.css: https://a.b/c.png isn\'t loaded. Pictures have to be in the theme\'s folder',
    'x: theme.css: there\'s no file "no.png" in its folder',
    'x: theme.css: nothing has the class "buton". Did you mean "button"?',
  ]);
  assert.deepEqual(its({}, { 'theme.css': '.shell { opacity: 0 }' }), ['x: theme.css: nothing has the class "shell". Did you mean "sheet"?']);
});

test('one of the user’s own takes the place of one with its name', () => {
  const [app, own] = ['App', 'Own'].map((name) => folder('same', { 'theme.json': { name, palettes } })) as [Folder, Folder];
  assert.deepEqual(readThemes([app, own]).themes.map(({ name }) => name), ['Own']);
  assert.equal(nearest('zzzzzz', ['accent']), null);
});

test('colours that no palette changes are found', () => {
  assert.deepEqual(fixedColours('/* #abcdef */ .a { color: #C8963E; box-shadow: 0 0 2px rgb(0 0 0 / 40%), 0 0 #fff } #add { color: var(--accent) }'), ['#C8963E']);
});

test('what says how something is stays the same in every theme and palette', () => {
  const its = { name: 'X', both: { good: 'var(--accent)' }, palettes: { a: { name: 'A', ...three, light: { danger: '#00ff00' } } } };
  const { themes, palettes, problems } = readThemes([{ id: 'x', isOwn: true, files: { 'theme.json': JSON.stringify(its), 'theme.css': '.window { --warn: blue }' } }]);
  assert.equal(problems.length, 3, JSON.stringify(problems));
  assert.ok(problems.every(({ words, isFatal }) => words.includes('the same in every theme') && !isFatal));
  const names = namesFor(themes[0]!, palettes[0]!, 'light', []);
  assert.ok(!('good' in names) && names.danger !== '#00ff00');
});
