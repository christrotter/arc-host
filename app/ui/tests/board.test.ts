import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { type Spot, inOrder, isWay, nearest } from '../src/model/focus.ts';
import { colourAt, phaseAt } from '../src/model/moves.ts';

const device = (name: string) =>
  JSON.parse(readFileSync(new URL(`../../../devices/${name}.json`, import.meta.url), 'utf8'));
const [keyboard, pedals] = [device('arcboard_mk22'), device('arcpedals_mk2')];

const MIDDLE = 2000;
/** Where a device's parts are from above, near enough: as its file has them, and the left half mirrored. */
const spotsOf = ({ parts }: { parts: { names: string[]; kind: string; at?: number[]; size?: number[]; rect?: number[] }[] }): Spot[] =>
  parts.flatMap(({ names, kind, at, size = [60, 60], rect }) => {
    const [x, y, wide, high] = rect ?? [at![0]! - size[0]! / 2, at![1]! - size[1]! / 2, size[0]!, size[1]!];
    return names.map((name, side): Spot => ({
      name, kind: kind as Spot['kind'],
      bounds: side ? [MIDDLE + x!, y!, MIDDLE + x! + wide!, y! + high!] : [MIDDLE - x! - wide!, y!, MIDDLE - x!, y! + high!],
    }));
  });

test('the arrow keys reach every part, and Tab goes through each once', () => {
  for (const parts of [spotsOf(keyboard), spotsOf(pedals)]) {
    const all = inOrder(parts);
    assert.equal(new Set(all.map((part) => part.name)).size, parts.length);
    const seen = new Set([all[0]!]);
    for (const part of seen) {
      for (const way of ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']) {
        const next = isWay(way) && nearest(parts, part, way);
        if (next) seen.add(next);
      }
    }
    const missed = all.filter((part) => !seen.has(part)).map((part) => part.name);
    assert.deepEqual(missed, []);
  }
  const parts = spotsOf(keyboard);
  const part = (name: string) => parts.find((one) => one.name === name)!;
  assert.equal(nearest(parts, part('L_R1_C1'), 'ArrowRight')?.name, 'L_R1_C2');
  assert.equal(nearest(parts, part('L_R1_C1'), 'ArrowDown')?.name, 'L_R2_C1');
  assert.equal(nearest(parts, part('R_R1_C6'), 'ArrowLeft')?.name, 'R_R1_C5');
  assert.deepEqual(inOrder(parts).slice(0, 2).map((one) => one.name), ['L_R1_C1', 'L_R1_C2']);
});

test('the colour of a led that moves', () => {
  const moves = { period: 1000, colours: ['#000000', '#c80000'], isStaggered: false, isStriped: false };
  assert.equal(colourAt(moves, phaseAt(moves, 0, 0.5)), 'rgb(0 0 0)');
  assert.equal(colourAt(moves, phaseAt(moves, 1250, 0.5)), 'rgb(100 0 0)');
  assert.equal(colourAt(moves, phaseAt(moves, 1500, 0.5)), 'rgb(200 0 0)');
  assert.equal(colourAt(moves, phaseAt({ ...moves, isStaggered: true }, 0, 0.5)), 'rgb(200 0 0)');
});
