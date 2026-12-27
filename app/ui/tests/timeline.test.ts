import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { ScansPoint } from '../src/types.ts';
import { columnsOf, kept, rangeOf, summaryOf, topOf, zoomed } from '../src/window/timeline.ts';

const point = (at: number, scans: number, more: Partial<ScansPoint> = {}): ScansPoint => ({
  at, seconds: 1, least: scans, middle: scans, most: scans, under: 0, longestUs: 1000, storageMs: 0, pages: 0, erases: 0, hostPackets: 0, ...more,
});

test('what is in view goes on with the time, unless a part was picked', () => {
  assert.deepEqual(rangeOf({ last: 3600 }, 0, 10_000), [6400, 10_000]);
  assert.deepEqual(rangeOf({ last: 3600 }, 9000, 10_000), [9000, 10_000]);
  assert.deepEqual(rangeOf({ all: true }, 9990, 10_000), [9940, 10_000], 'a minute at least');
  assert.deepEqual(rangeOf({ part: [1, 2] }, 0, 10_000), [1, 2]);
});

test('moving and zooming stay where there is something', () => {
  assert.deepEqual(kept([-500, 500], 0, 10_000), [0, 1000]);
  assert.deepEqual(kept([9500, 10_500], 0, 10_000), [9000, 10_000]);
  assert.deepEqual(kept([-500, 90_000], 0, 10_000), [0, 10_000]);
  assert.deepEqual(kept([5000, 5010], 0, 10_000), [4975, 5035]);
  assert.deepEqual(zoomed([0, 100], 25, 0.5), [12.5, 62.5]);
});

test('a line is cut where the keyboard was not there', () => {
  const scans = ({ middle }: ScansPoint) => middle;
  assert.deepEqual(columnsOf({ every: 1, points: [point(1, 5), point(3, 6), point(20, 7)] }, [scans]), [[1, 3, 4, 20], [5, 6, null, 7]]);
  assert.deepEqual(columnsOf({ every: 60, points: [point(0, 5), point(60, 6), point(180, 7)] }, [scans]), [[0, 60, 120, 180], [5, 6, null, 7]]);
});

test('a few high values go off the top', () => {
  assert.equal(topOf([...Array(200).fill(3000), 8900], 1200), 3900);
  assert.equal(topOf([2900, 3000, null], 1200), 3000);
  assert.equal(topOf([...Array(200).fill(0), 4], 1), 4, 'the rest is nothing');
  assert.equal(topOf([], 1200), 1200);
});

test('the numbers are of what is in view', () => {
  const points = [point(1, 9), point(2, 3000, { seconds: 3, storageMs: 6 }), point(3, 900, { under: 1, longestUs: 2500 }), point(9, 1)];
  assert.deepEqual(summaryOf(points, [2, 5]), { seconds: 4, under: 1, least: 900, middle: 3000, most: 3000, longestMs: 2.5, storageMs: 1.5 });
  assert.equal(summaryOf(points, [20, 30]), null);
});
