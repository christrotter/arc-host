import assert from 'node:assert/strict';
import { test } from 'node:test';

import { FIRST_FILTER, type Level, details, during, filesOf, filtered, lineAt, marked, read, sizeOf, tagsOf, toggled } from '../src/logs/read.ts';

const nameOf = (board: string) => (board === 'K1' ? 'keyboard' : board.slice(0, 3));
const AT = Date.parse('2026-12-20T10:00:00Z') / 1000;

const JSONL = [
  { time: '2026-12-20T10:00:00.250Z', level: 'debug', tags: ['layers'], board: 'K1', text: 'has layer 3', ms: 8.1, of: null },
  { time: '2026-12-20T10:00:01.000Z', level: 'warning', board: null, text: 'a save failed', files: ['base'] },
  { time: AT + 2, text: 'seconds' },
].map((line) => JSON.stringify(line)).join('\n');

test('a line of JSON says when, which board, what, and the rest', () => {
  const lines = read(`${JSONL}\n`, nameOf);
  assert.deepEqual(lines.map(({ cells }) => cells), [
    ['keyboard', 'layers', 'has layer 3', 'ms 8.1'],
    ['', '', 'a save failed', 'files ["base"]'],
    ['', '', 'seconds', ''],
  ]);
  assert.deepEqual(lines.map(({ level, at }) => [level, at]), [['debug', AT + 0.25], ['warning', AT + 1], [null, AT + 2]]);
  assert.deepEqual(details(lines[0]!).slice(3), [['board', 'K1'], ['text', 'has layer 3'], ['ms', '8.1']]);
});

test('a line that was cut off is there as it is', () => {
  const lines = read('{"time":"2026-1\n{"text":"back"}\n', nameOf);
  assert.deepEqual(lines.map(({ at, text }) => [at, text]), [[null, '{"time":"2026-1'], [null, 'back']]);
  assert.deepEqual(details(lines[0]!), [['', '{"time":"2026-1']]);
});

test('a search leaves the lines with that in any part, whichever way it is written', () => {
  const lines = read(JSONL, nameOf);
  const all = { levels: new Set<Level>(['debug', 'warning']), tags: new Set<string>() };
  const texts = (typed: string) => filtered(lines, all, typed).map(({ text }) => text);
  assert.deepEqual([texts('LAYER'), texts(' save '), texts('nothing'), texts(' ').length], [['has layer 3'], ['a save failed'], [], 3]);
  assert.deepEqual(marked('Save after save', 'save'), ['', 'Save', ' after ', 'save', '']);
  assert.deepEqual(marked('Save', ''), ['Save']);
});

test('only the levels and tags that are wanted are there', () => {
  const line = (level: string, ...tags: string[]) => JSON.stringify({ level, tags, text: [level, ...tags].join(' ') });
  const lines = read([line('error', 'saving'), line('info', 'wled'), line('debug', 'layers', 'haptic'), '{"level":"warning","text":"old"}', '{"cut'].join('\n'), nameOf);
  const texts = (levels: Level[], ...tags: string[]) => filtered(lines, { levels: new Set(levels), tags: new Set(tags) }).map(({ text }) => text);
  assert.deepEqual(filtered(lines, FIRST_FILTER).map(({ text }) => text), ['error saving', 'info wled', 'old', '{"cut']);
  assert.deepEqual(texts(['info', 'debug'], 'haptic', 'wled'), ['info wled', 'debug layers haptic']);
  assert.deepEqual(texts(['error'], 'wled'), []);
  assert.deepEqual(tagsOf(lines), ['haptic', 'layers', 'saving', 'wled']);
  assert.deepEqual([...toggled(toggled(new Set(['a']), 'b'), 'a')], ['b']);
});

test('a mark has its line, and a time its lines', () => {
  const lines = read(JSONL, nameOf);
  assert.equal(lineAt(lines, { at: AT, words: 'layer 3' }), lines[0]);
  assert.equal(lineAt(lines, { at: AT, words: 'saved' }), undefined);
  assert.deepEqual(during(lines, [AT + 1, AT + 9]), lines.slice(1));
});

test('the log that is written to now comes before those that are full', () => {
  const names = ['telemetry.1.csv', 'service.10.jsonl', 'service.2.jsonl', 'other.txt', 'service.jsonl', 'service.jsonl.old', 'savetest.jsonl', 'build.log'];
  assert.deepEqual(filesOf('service', names), ['service.jsonl', 'service.2.jsonl', 'service.10.jsonl']);
  assert.deepEqual([filesOf('savetest', names), filesOf('build', names)], [['savetest.jsonl'], []]);
  assert.deepEqual([sizeOf(12), sizeOf(18_200), sizeOf(4_990_000)], ['1 KB', '18 KB', '5.0 MB']);
});
