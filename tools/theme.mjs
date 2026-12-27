#!/usr/bin/env node
// Makes and checks themes for the app. docs/themes.md is the guide.
//
//     tools/theme.mjs list                   the themes, the app's and yours, and where they are
//     tools/theme.mjs new NAME [FROM]        a folder for a new one of yours, which starts from FROM (system if left out).
//                                            The app has it at once, under Settings, "Theme"
//     tools/theme.mjs check [THEME]          what's wrong with one, or with all, as far as its files say. Takes no time
//     tools/theme.mjs look THEME [OUT]       the same, and every page with it on a pretend keyboard, light and dark: pictures
//                                            in OUT, and which text is hard to read or cut off. Needs Rust and Xcode's tools
//
// THEME is a folder's name, one of yours first, or a path. It exits 1 if something has to be put right.

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { classesIn, readThemes } from '../app/ui/src/theme/format.ts';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const APPS = join(REPO, 'themes');
/** as `app/src/themes.rs` has it */
const OWN = process.env.ARC_HOST_THEMES ?? join(homedir(), 'Library/Application Support/arc-host/themes');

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

/** What's wrong with the themes at these places. The app's are read too, as one of them may be what a theme starts from. */
function problemsOf(paths) {
  const classes = classesIn(readFileSync(join(REPO, 'app/ui/src/style.css'), 'utf8'));
  const others = [...themesIn(APPS), ...themesIn(OWN)].filter((path) => !paths.includes(path));
  const { problems } = readThemes([...others, ...paths].map(read), { classes });
  const ids = paths.map((path) => basename(path));
  return problems.filter(({ id }) => ids.includes(id)).map(({ id, words }) => `${id}: ${words}`);
}

function list() {
  for (const path of [...themesIn(APPS), ...themesIn(OWN)]) console.log(path);
  console.log(`yours are in ${OWN}`);
}

function make(name, from = 'system') {
  const id = name.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '');
  if (!id) fail('it needs a name');
  const path = join(OWN, id);
  if (existsSync(path)) fail(`${path} is there already`);
  if (existsSync(join(APPS, id))) fail(`the app has a theme "${id}" already. Yours would take its place, so give it another name`);
  find(from);
  mkdirSync(path, { recursive: true });
  const its = { $schema: join(APPS, 'theme.schema.json'), name, from, both: {}, light: {}, dark: {} };
  writeFileSync(join(path, 'theme.json'), JSON.stringify(its, null, 2) + '\n');
  console.log(path);
}

function check(theme) {
  const paths = theme ? [find(theme)] : [...themesIn(APPS), ...themesIn(OWN)];
  const problems = problemsOf(paths);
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

async function look(theme, out) {
  const path = find(theme);
  const id = basename(path);
  const isApps = dirname(path) === APPS;
  const pictures = resolve(out ?? join(REPO, 'target/theme-look', id));
  rmSync(join(pictures, 'report.json'), { force: true });
  // short, as a socket's address can't be long
  const folder = mkdtempSync(join(tmpdir(), 'arc-theme-'));
  run('building the pretend keyboard', 'cargo', ['build', '--quiet', '-p', 'service', '--example', 'pretend']);
  const pretend = spawn(join(REPO, 'target/debug/examples/pretend'), [folder, join(REPO, 'crates/wire/tests/cases/many-cells')], { stdio: ['pipe', 'pipe', 'inherit'] });
  process.on('exit', () => {
    // asked to stop, it would first tidy up in the folder that's going away
    pretend.kill('SIGKILL');
    rmSync(folder, { recursive: true, force: true });
  });
  for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => process.exit(1));
  const socket = await new Promise((done) => {
    let said = '';
    pretend.stdout.on('data', (more) => {
      said += more;
      const found = /ARC_HOST_SOCKET='([^']+)'/.exec(said);
      if (found) done(found[1]);
    });
    pretend.on('exit', () => fail('the pretend keyboard ended'));
  });
  const script = join(folder, 'look.js');
  writeFileSync(script, `const THEME = ${JSON.stringify(id)};\n${readFileSync(join(REPO, 'tools/theme-look.js'), 'utf8')}`);
  // its own folder's other themes come too, as it may start from one
  const env = { ...process.env, ARC_HOST_THEMES: isApps ? folder + '/none' : dirname(path) };
  const said = run('the page', 'tools/page.sh', [socket, pictures, script], { env });
  const line = said.split('\n').findLast((one) => one.startsWith('{'));
  if (!line) fail(`the page said nothing of use:\n${said}`);
  const report = JSON.parse(line);
  writeFileSync(join(pictures, 'report.json'), JSON.stringify(report, null, 2) + '\n');
  const files = problemsOf([path]);
  for (const words of new Set([...files, ...report.problems])) console.log(words);
  for (const { mode, page, what, words, ratio, needs, text, under } of report.unreadable) {
    console.log(`hard to read: ${ratio}:1, needs ${needs}:1. ${text} on ${under}, ${what} "${words}", ${page}, ${mode}`);
  }
  for (const { mode, page, what, words } of report.cut) console.log(`cut off: ${what} "${words}", ${page}, ${mode}`);
  const count = files.length + report.problems.length + report.unreadable.length + report.cut.length;
  console.log(`${count === 0 ? 'ok' : `${count} to put right`}. Pictures and report.json: ${pictures}`);
  process.exit(count === 0 ? 0 : 1);
}

const [what, ...more] = process.argv.slice(2);
if (what === 'list') list();
else if (what === 'new' && more[0]) make(...more);
else if (what === 'check') check(more[0]);
else if (what === 'look' && more[0]) await look(...more);
else fail(readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(1, 12).map((line) => line.replace(/^\/\/ ?/, '')).join('\n'));
