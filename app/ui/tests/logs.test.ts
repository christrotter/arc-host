import assert from 'node:assert/strict';
import { test } from 'node:test';

import { FIRST_FILTER, type Level, details, filtered, find, kindOf, marked, read, sizeOf, tagsOf, toggled, widths } from '../src/logs/read.ts';

const nameOf = (board: string) => (board === 'K1' ? 'keyboard' : board.slice(0, 3));

const JSONL = [
  { time: '2026-12-20T10:00:00.000Z', level: 'debug', tags: ['layers'], board: 'K1', text: 'has layer 3', ms: 8.1, of: null },
  { time: '2026-12-20T10:00:01.000Z', level: 'warning', board: null, text: 'a save failed', files: ['base'] },
].map((line) => JSON.stringify(line)).join('\n');

test('a line of JSON says when, which board, what, and the rest', () => {
  const table = read(null, `${JSONL}\n`, nameOf);
  assert.equal(table.columns, null);
  assert.deepEqual(table.lines.map(({ cells }) => cells), [
    ['keyboard', 'layers', 'has layer 3', 'ms 8.1'],
    ['', '', 'a save failed', 'files ["base"]'],
  ]);
  assert.deepEqual(table.lines.map(({ level }) => level), ['debug', 'warning']);
  assert.deepEqual(details(table, table.lines[0]!).slice(3), [['board', 'K1'], ['text', 'has layer 3'], ['ms', '8.1']]);
});

test('a log goes on from where it was, also after a line that was cut off', () => {
  const table = read(read(null, `${JSONL}\n`, nameOf), '{"time":"2026-1\n{"text":"back"}\n', nameOf);
  assert.deepEqual(table.lines.slice(2).map(({ time, cells }) => [time, cells[2]]), [[null, '{"time":"2026-1'], [null, 'back']]);
  assert.deepEqual(details(table, table.lines[2]!), [['', '{"time":"2026-1']]);
});

test('columns have their names from the first line, and are as wide as what is in them', () => {
  const first = read(null, 'time,device,scans\n2026-12-20T10:00:00.000Z,K1,3000\n', nameOf);
  const table = read(first, '2026-12-20T10:00:01.000Z,K2222222222,123456789\n', nameOf);
  assert.deepEqual([table.columns, table.lines.map(({ cells }) => cells)], [['time', 'device', 'scans'], [['keyboard', '3000'], ['K22', '123456789']]]);
  assert.deepEqual(widths(table), [8, 9]);
  assert.deepEqual(details(table, table.lines[1]!), [['time', '2026-12-20T10:00:01.000Z'], ['device', 'K2222222222'], ['scans', '123456789']]);
  // one with only its first line in it
  assert.deepEqual(read(null, 'time,device,scans\n', nameOf).lines, []);
});

test('a search finds any part of a line, whichever way it is written', () => {
  const { lines } = read(null, `${JSONL}\n`, nameOf);
  assert.deepEqual([find(lines, 'A'), find(lines, ' SAVE '), find(lines, 'nothing'), find(lines, ' ')], [[0, 1], [1], [], []]);
  assert.deepEqual(marked('Save after save', 'save'), ['', 'Save', ' after ', 'save', '']);
  assert.deepEqual(marked('Save', ''), ['Save']);
});

test('only the levels and tags that are wanted are there', () => {
  const line = (level: string, ...tags: string[]) => JSON.stringify({ level, tags, text: [level, ...tags].join(' ') });
  const log = [line('error', 'saving'), line('info', 'wled'), line('debug', 'layers', 'haptic'), '{"level":"warning","text":"old"}', '{"cut'];
  const { lines } = read(null, log.join('\n'), nameOf);
  const texts = (levels: Level[], ...tags: string[]) =>
    filtered(lines, { levels: new Set(levels), tags: new Set(tags) }).map(({ cells }) => cells[2]);
  assert.deepEqual(filtered(lines, FIRST_FILTER).map(({ cells }) => cells[2]), ['error saving', 'old', '{"cut']);
  assert.deepEqual(texts(['info', 'debug'], 'haptic', 'wled'), ['info wled', 'debug layers haptic']);
  assert.deepEqual(texts(['error'], 'wled'), []);
  assert.deepEqual(tagsOf(lines), ['haptic', 'layers', 'saving', 'wled']);
  assert.deepEqual([...toggled(toggled(new Set(['a']), 'b'), 'a')], ['b']);
  assert.deepEqual(find(lines, 'haptic'), [2]);
});

test('the log that is written to now comes before those that are full', () => {
  const names = ['telemetry.1.csv', 'service.2.jsonl', 'other.txt', 'service.jsonl', 'savetest.jsonl', 'service.1.jsonl', 'telemetry.csv'];
  assert.deepEqual(names.toSorted((a, b) => kindOf(a).order - kindOf(b).order), [
    'service.jsonl', 'service.1.jsonl', 'service.2.jsonl', 'telemetry.csv', 'telemetry.1.csv', 'savetest.jsonl', 'other.txt',
  ]);
  assert.deepEqual([kindOf('service.1.jsonl').title, kindOf('other.txt').title], ['What happened', 'other.txt']);
  assert.deepEqual([sizeOf(12), sizeOf(18_200), sizeOf(4_990_000)], ['1 KB', '18 KB', '5.0 MB']);
});
