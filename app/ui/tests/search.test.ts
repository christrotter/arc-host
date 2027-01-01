import assert from 'node:assert/strict';
import { test } from 'node:test';

import { search } from '../src/editor/search.ts';

const groups = [
  {
    title: 'Yours',
    codes: [
      { name: 'KC_BSPC', cap: '⌫', title: 'Backspace', number: 42, also: ['KC_BACKSPACE'], colour: '#ff0000' },
      { name: 'KC_ENTER', cap: '⏎', title: 'Return', number: 40, also: ['KC_ENT'] },
      { name: 'COPY', cap: 'COPY', title: '⌘ C', number: 2054 },
      { name: 'COPY_IT', cap: 'COPY IT', title: 'Copies', number: 2054 },
    ],
  },
  { title: 'Layers', codes: [{ name: 'LT(_NAV, …)', cap: '…', title: 'Another key when tapped, NAV when held' }] },
  {
    title: 'Editing',
    codes: [
      { name: 'KC_ENT', cap: '⏎', title: 'Return', number: 40, also: ['KC_ENTER'] },
      { name: 'KC_BSPC', cap: '⌫', title: 'Backspace', number: 42, also: ['KC_BACKSPACE'] },
      { name: 'KC_PENT', cap: '⏎', title: 'Number pad: Enter', number: 88, also: ['KC_KP_ENTER'] },
      { name: 'KC_E', cap: 'E', title: 'E', number: 8 },
      { name: 'KC_LSFT', cap: '⇧', title: 'Left shift', number: 225 },
    ],
  },
  {
    title: 'Everything else',
    codes: [
      { name: 'AS_UP', cap: 'AS UP', title: 'auto shift up', number: 31000 },
      { name: 'KC_OPER', cap: 'OPER', title: 'operator', number: 161, also: ['KC_SHIFT_SOMETHING'] },
    ],
  },
];
const found = (typed: string) => search(groups, typed).codes.map(({ name }) => name);

test('a keycode is found once, the way the user has it', () => {
  assert.deepEqual(found('backspace'), ['KC_BSPC']);
  assert.equal(search(groups, 'backspace').codes[0]?.colour, '#ff0000');
  assert.deepEqual(found('enter'), ['KC_ENTER', 'KC_PENT']);
  assert.deepEqual(found('return'), ['KC_ENTER']);
  // these two only do the same
  assert.deepEqual(found('copy'), ['COPY', 'COPY_IT']);
});

test('what fits best comes first', () => {
  assert.equal(found('e')[0], 'KC_E');
  assert.deepEqual(found('kc_kp'), ['KC_PENT']);
  assert.deepEqual(found('nav'), ['LT(_NAV, …)']);
  assert.deepEqual(found('shift'), ['KC_LSFT', 'AS_UP', 'KC_OPER']);
  assert.deepEqual(found('layer'), ['LT(_NAV, …)']);
  assert.deepEqual(found('nothing like it'), []);
});

test('ten are listed, each once, and it says how many more there are', () => {
  assert.deepEqual(found(' ').slice(0, 5), ['KC_BSPC', 'KC_ENTER', 'COPY', 'COPY_IT', 'LT(_NAV, …)']);
  assert.equal(search(groups, '').more, 0);
  const codes = Array.from({ length: 13 }, (_, i) => ({ name: `KC_F${i + 1}`, cap: `F${i + 1}`, title: `F${i + 1}` }));
  const long = [{ title: 'Long', codes }, { title: 'Again', codes }];
  for (const typed of ['', 'f']) {
    const { codes: shown, more } = search(long, typed);
    assert.deepEqual([shown.length, more], [10, 3]);
  }
});
