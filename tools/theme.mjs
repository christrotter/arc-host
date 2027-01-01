#!/usr/bin/env node
// Makes and checks themes for the app. docs/themes.md is the guide.
//
//     tools/theme.mjs list                   the themes and palettes, the app's and yours, and where they are
//     tools/theme.mjs new NAME [FROM]        a folder for a new one of yours, which starts from FROM (system if left out).
//                                            The app has it at once, under Settings, "Theme"
//     tools/theme.mjs check [THEME]          what's wrong with one, or with all, as far as its files say. Takes no time
//     tools/theme.mjs look THEME [PALETTE,…] [OUT]
//                                            the same, and every page with it on a pretend keyboard, light and dark, in each of
//                                            its own palettes or in the ones that are named: pictures in OUT, and which text is
//                                            hard to read or cut off. Needs Rust and Xcode's tools
//
// THEME is a folder's name, one of yours first, or a path. PALETTE is one of the theme's own by its short name, or any as
// `list` has them, such as app:keyboard. It exits 1 if something has to be put right.

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { availableParallelism, homedir, tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { classesIn, fileOf, fixedColours, readThemes } from '../app/ui/src/theme/format.ts';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const APPS = join(REPO, 'themes');
const APPS_PALETTES = join(REPO, 'palettes');
/** as `app/src/themes.rs` has it */
const OWN = process.env.ARC_HOST_THEMES ?? join(homedir(), 'Library/Application Support/arc-host/themes');

const OWN_PALETTES = join(dirname(OWN), 'palettes');

const fail = (words) => {
  console.error(words);
  process.exit(1);
};
const isFolder = (path) => existsSync(path) && statSync(path).isDirectory();
const themesIn = (folder) =>
  isFolder(folder) ? readdirSync(folder).filter((name) => !name.startsWith('.') && isFolder(join(folder, name))).map((name) => join(folder, name)) : [];

/** Text for what's read here, and anything for the other files, which only have to be there. */
function read(path) {
  const files = {};
  for (const name of readdirSync(path)) {
    if (name === 'theme.json' || name === 'theme.css') files[name] = readFileSync(join(path, name), 'utf8');
    else if (/\.(ttf|otf|woff2|png|jpg|gif|webp|svg)$/i.test(name)) files[name] = 'there';
  }
  return { id: basename(path), isOwn: dirname(path) !== APPS, files };
}

function find(theme) {
  const found = [join(OWN, theme), join(APPS, theme), resolve(theme)].find((path) => existsSync(join(path, 'theme.json')));
  return found ?? fail(`there's no theme "${theme}": tools/theme.mjs list has them`);
}

const palettesIn = (folder) =>
  Object.fromEntries((isFolder(folder) ? readdirSync(folder) : []).filter((name) => /^[^.].*\.json$/.test(name)).map((name) => [name.slice(0, -5), readFileSync(join(folder, name), 'utf8')]));

/** The themes at these places and every other, with the palettes. One at these places wins over another with its name. */
function readAll(paths = []) {
  const classes = classesIn(readFileSync(join(REPO, 'app/ui/src/style.css'), 'utf8'));
  const others = [...themesIn(APPS), ...themesIn(OWN)].filter((path) => !paths.includes(path));
  return readThemes([...others, ...paths].map(read), { classes }, { app: palettesIn(APPS_PALETTES), yours: palettesIn(OWN_PALETTES) });
}

/** What's wrong with the themes at these places. */
function problemsOf(paths) {
  const ids = paths.map((path) => basename(path));
  return readAll(paths).problems.filter(({ id }) => ids.includes(id)).map(({ id, words }) => `${id}: ${words}`);
}

/** Not wrong, but maybe not meant. */
function notesOf(path) {
  const css = join(path, 'theme.css');
  const fixed = existsSync(css) ? fixedColours(readFileSync(css, 'utf8')) : [];
  return fixed.length === 0 ? [] : [`note: ${basename(path)}: theme.css has colours that stay the same in every palette: ${fixed.join(', ')}. var(--accent) and the like change with it`];
}

function list() {
  for (const path of [...themesIn(APPS), ...themesIn(OWN)]) console.log(path);
  for (const { key, name } of readAll().palettes) console.log(`${key}  ${name}`);
  console.log(`yours are in ${OWN} and ${OWN_PALETTES}`);
}

function make(name, from = 'system') {
  const id = name.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '');
  if (!id) fail('it needs a name');
  const path = join(OWN, id);
  if (existsSync(path)) fail(`${path} is there already`);
  if (existsSync(join(APPS, id))) fail(`the app has a theme "${id}" already. Yours would take its place, so give it another name`);
  find(from);
  mkdirSync(path, { recursive: true });
  const its = { $schema: join(APPS, 'theme.schema.json'), name, from, both: {}, palettes: {} };
  writeFileSync(join(path, 'theme.json'), JSON.stringify(its, null, 2) + '\n');
  console.log(path);
}

function check(theme) {
  const paths = theme ? [find(theme)] : [...themesIn(APPS), ...themesIn(OWN)];
  const problems = problemsOf(paths);
  if (!theme) {
    const files = [...Object.keys(palettesIn(APPS_PALETTES)), ...Object.keys(palettesIn(OWN_PALETTES))].map(fileOf);
    problems.push(...readAll().problems.filter(({ id }) => files.includes(id)).map(({ id, words }) => `${id}: ${words}`));
  }
  for (const words of paths.flatMap(notesOf)) console.log(words);
  for (const words of problems) console.log(words);
  console.log(problems.length === 0 ? `ok: ${paths.map((path) => basename(path)).join(', ')}` : `${problems.length} to put right`);
  process.exit(problems.length === 0 ? 0 : 1);
}

/** Runs something to its end. Only what it says when it fails is shown. */
function run(words, command, args, more = {}) {
  const { status, stdout, stderr } = spawnSync(command, args, { cwd: REPO, encoding: 'utf8', ...more });
  if (status !== 0) fail(`${words} failed:\n${stdout}${stderr}`);
  return stdout;
}

/** How many are looked at beside each other: each has a pretend keyboard and a page of its own. */
const AT_ONCE = Math.max(1, Math.min(4, Math.floor(availableParallelism() / 2)));

async function look(theme, ...more) {
  const path = find(theme);
  const id = basename(path);
  const { themes, palettes } = readAll([path]);
  const its = themes.find((one) => one.id === id);
  if (!its) fail(problemsOf([path]).join('\n'));
  const keyOf = (name) => [name, `theme:${id}/${name}`, ...its.palettes.filter((key) => key.endsWith(`/${name}`))].find((key) => palettes.some((one) => one.key === key));
  const isNames = more[0]?.split(',').every(keyOf);
  if (more[1] && !isNames) fail(`there's no palette "${more[0]}": tools/theme.mjs list has them`);
  const keys = isNames ? more[0].split(',').map(keyOf) : its.palettes;
  const pictures = resolve((isNames ? more[1] : more[0]) ?? join(REPO, 'target/theme-look', id));
  run('building the pretend keyboard', 'cargo', ['build', '--quiet', '-p', 'service', '--example', 'pretend']);
  // so that only one builds the page and its tool, if they need it
  run('building the page', 'tools/page.sh', ['--build']);
  const files = problemsOf([path]);
  for (const words of [...files, ...notesOf(path)]) console.log(words);
  let count = files.length;
  const left = [...keys];
  const next = async () => {
    for (let key = left.shift(); key; key = left.shift()) {
      const found = await lookIn(path, key, join(pictures, key.split(/[:/]/).at(-1)), files);
      count += found;
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, next));
  console.log(`${count === 0 ? 'ok' : `${count} to put right`}. Pictures and report.json, in a folder for each palette: ${pictures}`);
  process.exit(count === 0 ? 0 : 1);
}

/** Looks at a theme in one palette, and gives how much there is to put right. */
async function lookIn(path, key, pictures, files) {
  const id = basename(path);
  rmSync(join(pictures, 'report.json'), { force: true });
  // short, as a socket's address can't be long
  const folder = mkdtempSync(join(tmpdir(), 'arc-theme-'));
  const pretend = spawn(join(REPO, 'target/debug/examples/pretend'), [folder, join(REPO, 'crates/wire/tests/cases/many-cells')], { env: { ...process.env, ARC_PRETEND_WEEKS: '1' }, stdio: ['pipe', 'pipe', 'inherit'] });
  let isOver = false;
  const end = () => {
    if (isOver) return;
    isOver = true;
    // asked to stop, it would first tidy up in the folder that's going away
    pretend.kill('SIGKILL');
    rmSync(folder, { recursive: true, force: true });
  };
  process.on('exit', end);
  for (const signal of ['SIGINT', 'SIGTERM']) process.once(signal, () => process.exit(1));
  const socket = await new Promise((done) => {
    let said = '';
    pretend.stdout.on('data', (more) => {
      said += more;
      const found = /ARC_HOST_SOCKET='([^']+)'/.exec(said);
      if (found) done(found[1]);
    });
    pretend.on('exit', () => isOver || fail('the pretend keyboard ended'));
  });
  const script = join(folder, 'look.js');
  writeFileSync(script, `const [THEME, PALETTE] = ${JSON.stringify([id, key])};\n${readFileSync(join(REPO, 'tools/theme-look.js'), 'utf8')}`);
  // its own folder's other themes come too, as it may start from one, and the palettes next to it
  const isApps = dirname(path) === APPS && !key.startsWith('yours:');
  const env = { ...process.env, ARC_HOST_THEMES: isApps ? folder + '/none' : dirname(path) === APPS ? OWN : dirname(path) };
  const page = spawn('tools/page.sh', [socket, pictures, script], { cwd: REPO, env, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '';
  for (const from of [page.stdout, page.stderr]) from.on('data', (more) => (said += more));
  const status = await new Promise((done) => page.on('close', done));
  end();
  const line = said.split('\n').findLast((one) => one.startsWith('{'));
  if (status !== 0 || !line) fail(`the page said nothing of use:\n${said}`);
  const report = JSON.parse(line);
  writeFileSync(join(pictures, 'report.json'), JSON.stringify(report, null, 2) + '\n');
  // the files' own are said already
  const problems = [...new Set(report.problems)].filter((words) => !files.includes(words));
  for (const words of problems) console.log(`${words}, ${key}`);
  for (const { mode, page, what, words, ratio, needs, text, under } of report.unreadable) {
    console.log(`hard to read: ${ratio}:1, needs ${needs}:1. ${text} on ${under}, ${what} "${words}", ${page}, ${mode}, ${key}`);
  }
  for (const { mode, page, what, words } of report.cut) console.log(`cut off: ${what} "${words}", ${page}, ${mode}, ${key}`);
  return problems.length + report.unreadable.length + report.cut.length;
}

const [what, ...more] = process.argv.slice(2);
if (what === 'list') list();
else if (what === 'new' && more[0]) make(...more);
else if (what === 'check') check(more[0]);
else if (what === 'look' && more[0]) await look(...more);
else fail(readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(1, 16).map((line) => line.replace(/^\/\/ ?/, '')).join('\n'));
