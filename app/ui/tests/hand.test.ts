import assert from 'node:assert/strict';
import { test } from 'node:test';

import { Hand } from '../src/model/hand.ts';

const rest = (hand: Hand) => {
  let steps = 0;
  while (hand.step(16, false)) assert.ok(++steps < 200, 'it comes to rest');
  return steps * 16;
};
/** Where something in the whole picture is once it's zoomed. */
const seen = ({ near, pan }: Hand, at: number, i: 0 | 1) => (at - pan[i]) / near;

test('the wheel comes closer to what is under the pointer, all the way', () => {
  const hand = new Hand();
  hand.zoom(-400, 0.5, -0.3, 0.15);
  do {
    assert.ok(Math.abs(seen(hand, 0.5, 0) - 0.5) < 0.002 && Math.abs(seen(hand, -0.3, 1) + 0.3) < 0.002, JSON.stringify(hand));
  } while (hand.step(16, false));
  assert.ok(hand.near < 0.6);
  // from another place, and back out from a third
  hand.zoom(-5000, -0.9, 0.9, 0.15);
  rest(hand);
  assert.equal(hand.near, 0.15);
  hand.zoom(9999, 0.2, 0.2, 0.15);
  rest(hand);
  assert.deepEqual([hand.near, ...hand.pan].map(Math.abs), [1, 0, 0]);
});

test('a turn stays while it is held, and springs back', () => {
  const hand = new Hand();
  hand.drag(100, -50);
  assert.equal(hand.step(16, false), false);
  assert.ok(hand.turn[0] > 0.5 && hand.turn[1] < -0.2);
  hand.letGo();
  const took = rest(hand);
  assert.ok(took > 200 && took < 1200, `${took} ms`);
  assert.deepEqual(hand.turn, [0, 0]);
  // more than once round is the short way back
  hand.drag(1100, 0);
  hand.letGo();
  assert.ok(Math.abs(hand.turn[0]) < 0.4);
  // and at once for whoever wants nothing to move
  hand.step(16, true);
  assert.deepEqual(hand.turn, [0, 0]);
});

test('a locked turn stays, also after another one, until it is reset', () => {
  const hand = new Hand();
  hand.drag(100, -50);
  const locked = [...hand.turn];
  hand.lock();
  rest(hand);
  assert.deepEqual(hand.turn, locked);
  hand.drag(60, 20);
  hand.letGo();
  rest(hand);
  assert.deepEqual(hand.turn, locked);
  // it's taken to a part and back
  const kept = hand.kept!;
  hand.reset();
  rest(hand);
  assert.deepEqual([...hand.turn, hand.isAway], [0, 0, false]);
  hand.reset(kept);
  rest(hand);
  assert.deepEqual(hand.turn, locked);
});
