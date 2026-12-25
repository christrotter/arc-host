import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { inOrder, isWay, nearest } from '../src/board/focus.ts';
import { type Device, type Geometry, artPixel, geometry, PEDALS_SHARE } from '../src/board/geometry.ts';
import { fit } from '../src/board/legend.ts';
import { colourAt, phaseAt } from '../src/board/moves.ts';
import { box, circle } from '../src/board/outline.ts';
import { fillRuns, hatchRuns, runsPath, strokeRuns, zigzagRuns } from '../src/board/pixels.ts';

const device = (name: string): Device =>
  JSON.parse(readFileSync(new URL(`../../../devices/${name}.json`, import.meta.url), 'utf8'));
const [keyboard, pedals] = [device('arcboard_mk22'), device('arcpedals_mk2')];

/** Both boards as they are in a window this wide. */
function drawn(width: number, isPixels: boolean): Geometry[] {
  const art = isPixels ? artPixel(keyboard, width, 2) : null;
  return [geometry(keyboard, width, art, 11), geometry(pedals, width * PEDALS_SHARE, art, 11)];
}

/** The pixels of a path, as `runsPath` writes them. */
function cells(path: string): Set<string> {
  const all = new Set<string>();
  for (const [, x, y, w, h] of path.matchAll(/M(\d+) (\d+)h(\d+)v(\d+)h-\d+z/g)) {
    for (let row = +y!; row < +y! + +h!; row++) for (let at = +x!; at < +x! + +w!; at++) all.add(`${at},${row}`);
  }
  return all;
}

test('a shape fills every pixel that it touches', () => {
  const clip = [0, 0, 20, 20] as [number, number, number, number];
  assert.deepEqual(fillRuns(box(1.5, 1.5, 2, 1), clip), [1, 1, 4, 2, 1, 4]);
  assert.deepEqual(fillRuns(box(2, 2, 3, 1), clip), [2, 2, 5], 'one that ends on a pixel does not go over it');
  assert.deepEqual(fillRuns(box(-5, 18, 10, 10), clip), [18, 0, 5, 19, 0, 5], 'what is outside is cut off');
  assert.equal(runsPath([1, 1, 4, 2, 1, 4]), 'M1 1h3v2h-3z', 'rows under each other are one box');
  const ring = strokeRuns(circle(10, 10, 6), clip);
  const whole = cells(runsPath(fillRuns(circle(10, 10, 6.6), clip)));
  assert.ok([...cells(runsPath(ring))].every((cell) => whole.has(cell)));
  const hatched = hatchRuns(fillRuns(box(0, 0, 8, 8), clip), 4);
  assert.equal(cells(runsPath(hatched)).size, 16, 'a quarter of it');
  assert.deepEqual(zigzagRuns([2.5, 5.5], [9.5, 5.5]), [4, 4, 6, 4, 8, 10, 5, 2, 4, 5, 6, 8]);
});

test('every part is inside its board, and has its own place to click', () => {
  for (const width of [560, 860, 1400]) {
    for (const board of drawn(width, true)) {
      const owner = new Map<string, string>();
      for (const part of board.parts) {
        const mine = cells(part.hit ?? part.body);
        assert.ok(mine.size > 0, `${part.name} at ${width}`);
        for (const cell of mine) {
          const [x, y] = cell.split(',').map(Number) as [number, number];
          assert.ok(x >= 0 && x < board.width && y >= board.bar - 1 && y < board.height, `${part.name} at ${width}`);
          owner.set(cell, part.name);
        }
      }
      // what's drawn later is on top, and leaves enough of what's under it
      const left = new Map<string, number>();
      owner.forEach((name) => left.set(name, (left.get(name) ?? 0) + 1));
      for (const part of board.parts) {
        const share = (left.get(part.name) ?? 0) / cells(part.hit ?? part.body).size;
        assert.ok(share > 0.5, `${part.name} at ${width} shows only ${Math.round(share * 100)}%`);
      }
    }
  }
});

test('the smooth look has the same parts in the same places', () => {
  const [pixels, smooth] = [drawn(1000, true), drawn(1000, false)];
  smooth.forEach((board, i) => {
    const grid = pixels[i]!;
    board.parts.forEach((part, at) => {
      const other = grid.parts[at]!;
      assert.equal(part.name, other.name);
      part.bounds.forEach((side, n) => assert.ok(Math.abs(side - other.bounds[n]! * grid.unit) < 0.01, part.name));
      assert.equal(!part.light, !other.light);
      assert.ok(!part.light || part.light.hatch().length > 0);
    });
  });
});

test('the arrow keys reach every part, and Tab goes through each once', () => {
  for (const board of drawn(860, true)) {
    const all = inOrder(board.parts);
    assert.equal(new Set(all.map((part) => part.name)).size, board.parts.length);
    const seen = new Set([all[0]!]);
    for (const part of seen) {
      for (const way of ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']) {
        const next = isWay(way) && nearest(board.parts, part, way);
        if (next) seen.add(next);
      }
    }
    const missed = all.filter((part) => !seen.has(part)).map((part) => part.name);
    assert.deepEqual(missed, []);
  }
  const [board] = drawn(860, true) as [Geometry, Geometry];
  const part = (name: string) => board.parts.find((one) => one.name === name)!;
  assert.equal(nearest(board.parts, part('L_R1_C1'), 'ArrowRight')?.name, 'L_R1_C2');
  assert.equal(nearest(board.parts, part('L_R1_C1'), 'ArrowDown')?.name, 'L_R2_C1');
  assert.equal(nearest(board.parts, part('R_R1_C6'), 'ArrowLeft')?.name, 'R_R1_C5');
  assert.deepEqual(inOrder(board.parts).slice(0, 2).map((one) => one.name), ['L_R1_C1', 'L_R1_C2']);
});

test('a legend is wrapped, made smaller and in the end cut', () => {
  const measure = (text: string) => text.length * 0.5;
  const place = { width: 40, height: 40, size: 10, tall: 1 };
  assert.deepEqual(fit('MO NAV', place, measure), { lines: ['MO NAV'], size: 10 });
  assert.deepEqual(fit('switch tabs', place, measure), { lines: ['switch', 'tabs'], size: 10 });
  const long = fit('superwhisper', place, measure);
  assert.ok(long.size < 10 && long.lines.length === 1, 'a word is made smaller before it is cut');
  const longer = fit('a'.repeat(30), place, measure);
  assert.ok(longer.lines.length > 1 && longer.lines.join('') === 'a'.repeat(30));
  const most = fit('word '.repeat(60).trim(), place, measure);
  assert.ok(most.lines.length * most.size <= 40 && most.lines.at(-1)!.endsWith('…'));
});

test('the colour of a led that moves', () => {
  const moves = { period: 1000, colours: ['#000000', '#c80000'], isStaggered: false, isStriped: false };
  assert.equal(colourAt(moves, phaseAt(moves, 0, 0.5)), 'rgb(0 0 0)');
  assert.equal(colourAt(moves, phaseAt(moves, 1250, 0.5)), 'rgb(100 0 0)');
  assert.equal(colourAt(moves, phaseAt(moves, 1500, 0.5)), 'rgb(200 0 0)');
  assert.equal(colourAt(moves, phaseAt({ ...moves, isStaggered: true }, 0, 0.5)), 'rgb(200 0 0)');
});
