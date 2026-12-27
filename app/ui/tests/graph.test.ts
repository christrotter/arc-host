import assert from 'node:assert/strict';
import { test } from 'node:test';

import { dateOf, dayTicks, nearest, numberOf, pathOf, scale, ticks } from '../src/window/graph.ts';

test('ticks are round and go around all of it', () => {
  assert.deepEqual(ticks(-10, 30, 4), [-10, 0, 10, 20, 30]);
  assert.deepEqual(ticks(-12, 47, 4), [-20, 0, 20, 40, 60]);
  assert.deepEqual(ticks(1090, 1812, 4), [1000, 1200, 1400, 1600, 1800, 2000]);
  assert.deepEqual(ticks(0, 0.3, 3), [0, 0.1, 0.2, 0.3]);
  assert.ok(ticks(5, 5, 4).length >= 2, 'one value has some around it');
});

test('days on the axis end with the last one', () => {
  const to = numberOf('2026-12-27');
  assert.deepEqual(dayTicks(to - 7, to, 6).map(dateOf), ['2026-12-21', '2026-12-23', '2026-12-25', '2026-12-27']);
  assert.ok(dayTicks(to - 700, to, 6).length <= 6);
});

test('a line starts anew where it is cut', () => {
  const dots = [0, 1, 5].map((x) => ({ x, y: 2 }));
  assert.equal(pathOf(dots, (before, now) => now.x - before.x > 2), 'M0.0 2.0L1.0 2.0M5.0 2.0');
  assert.equal(pathOf([]), '');
});

test('a scale, also for one value', () => {
  assert.equal(scale([0, 10], [100, 200])(5), 150);
  assert.equal(scale([3, 3], [100, 200])(3), 150);
  assert.deepEqual([nearest([3, 9, 6], 7), nearest([], 7)], [6, null]);
});
