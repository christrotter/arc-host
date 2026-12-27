import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { BallCare, Board } from '../src/types.ts';
import { dayOf, dueOf, lengthOf, sinceOf, spanOf, timeOf, withDue } from '../src/window/days.ts';

const ball = (some: Partial<BallCare>): BallCare =>
  ({ ball: 'right', title: 'Right ball', cleaned: '2026-12-01', days: 26, mm: 0, dueInDays: 19, neededOn: null, ...some });

test('lengths and times are in units that a person would use', () => {
  assert.deepEqual([0, 254, 12_340, 340_000, 4_260_000].map(lengthOf), ['0 cm', '25 cm', '12.3 m', '340 m', '4.3 km']);
  assert.deepEqual([400, 99_000, 100_000, 3_600_000].map(timeOf), ['0 s', '99 s', '2 min', '60 min']);
});

test('a date is that day everywhere, with the year if it is another', () => {
  const [one, other] = [dayOf('2026-12-01', new Date(2026, 11, 27)), dayOf('2025-12-01', new Date(2026, 11, 27))];
  assert.match(one, /\b1\b/);
  assert.doesNotMatch(one, /2026/);
  assert.match(other, /2025/);
  assert.equal(spanOf('2026-12-01', '2026-12-01'), dayOf('2026-12-01'));
});

test('when a ball is due', () => {
  assert.match(sinceOf(ball({})), /^Cleaned 26 days ago, on /);
  assert.equal(sinceOf(ball({ days: 0 })), 'Cleaned today');
  assert.equal(sinceOf(ball({ cleaned: null, days: null })), 'No cleaning entered yet');
  const all = [null, 19, 1, 0, -1, -3].map((dueInDays) => dueOf(ball({ dueInDays })));
  assert.deepEqual(all, ['', '. It’s due in 19 days', '. It’s due in 1 day', '. It’s due today', '. It was due 1 day ago', '. It was due 3 days ago']);
});

test('a ball that is due is said only when nothing is worse', () => {
  const board = (trackballsDue: string[] | null) => ({ trackballsDue }) as Board;
  const well = { words: 'Connected', kind: 'ready' };
  assert.equal(withDue(well, undefined), well);
  assert.equal(withDue(well, board([])), well);
  assert.deepEqual(withDue(well, board(['Left ball'])), { words: 'Left ball is due for cleaning', kind: 'warn' });
  assert.equal(withDue(well, board(['Right ball', 'Left ball'])).words, 'Both trackballs are due for cleaning');
  const bad = { words: 'Not plugged in', kind: '' };
  assert.equal(withDue(bad, board(['Left ball'])), bad);
});
