import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { inOrder, isWay, nearest } from '../src/board/focus.ts';
import { type Device, type Geometry, geometry, PEDALS_SHARE } from '../src/board/geometry.ts';
import { fit } from '../src/board/legend.ts';
import { colourAt, phaseAt } from '../src/board/moves.ts';

const device = (name: string): Device =>
  JSON.parse(readFileSync(new URL(`../../../devices/${name}.json`, import.meta.url), 'utf8'));
const [keyboard, pedals] = [device('arcboard_mk22'), device('arcpedals_mk2')];

/** Both boards as they are in a window this wide. */
const drawn = (width: number): Geometry[] => [geometry(keyboard, width), geometry(pedals, width * PEDALS_SHARE)];

/** The points whose middle is in a path, as `outlinePath` writes them. */
function cells(path: string): Set<string> {
  const rings = path.split('z').filter(Boolean).map((ring) => [...ring.matchAll(/(-?[\d.]+) (-?[\d.]+)/g)].map(([, x, y]) => [Number(x), Number(y)] as const));
  const all = new Set<string>();
  const rows = rings.flat().map(([, y]) => y);
  for (let row = Math.floor(Math.min(...rows)); row < Math.max(...rows); row++) {
    const middle = row + 0.5;
    const crossed: number[] = [];
    for (const ring of rings) {
      ring.forEach(([bx, by], i) => {
        const [ax, ay] = ring.at(i - 1)!;
        if (ay <= middle !== by <= middle) crossed.push(ax + ((middle - ay) / (by - ay)) * (bx - ax));
      });
    }
    crossed.sort((a, b) => a - b);
    for (let i = 0; i + 1 < crossed.length; i += 2) {
      for (let at = Math.ceil(crossed[i]! - 0.5); at + 0.5 < crossed[i + 1]!; at++) all.add(`${at},${row}`);
    }
  }
  return all;
}

test('every part is inside its board, and has its own place to click', () => {
  for (const width of [560, 860, 1400]) {
    for (const board of drawn(width)) {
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

test('the arrow keys reach every part, and Tab goes through each once', () => {
  for (const board of drawn(860)) {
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
  const [board] = drawn(860) as [Geometry, Geometry];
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
