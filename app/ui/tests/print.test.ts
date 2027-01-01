import assert from 'node:assert/strict';
import { test } from 'node:test';

import { FIRST, GROUPS, type Paint, coat, coatOf, groupOf, isIn, isSame, painted, painting } from '../src/model/coats.ts';
import { SCHEMES, listOf, printOf, using } from '../src/print/paint.ts';

const RED = { colour: '#c3272b' };
const at = (paint: Paint, piece: string) => coatOf(paint, piece)!.colour;
const SHELLS = ['L_body_shell', 'R_body_shell'];

test('a colour goes on both halves, one half or one piece, and nowhere else', () => {
  const both = painting(FIRST, 'R_R1_C1', 'both', RED);
  assert.deepEqual(['L_R1_C1', 'R_R3_C2'].map((one) => at(both, one)), ['#c3272b', '#c3272b']);
  const half = painting(FIRST, 'R_R1_C1', 'half', RED);
  assert.deepEqual(['L_R1_C1', 'R_R3_C2'].map((one) => at(half, one)), ['#151517', '#c3272b']);
  const one = painting(FIRST, 'R_R1_C1', 'one', RED);
  assert.deepEqual(['R_R1_C1', 'R_R3_C2', 'L_R1_C1'].map((key) => at(one, key)), ['#c3272b', '#151517', '#151517']);
  for (const paint of [both, half, one]) for (const key of ['R_THUMB_1', 'L_ball', ...SHELLS]) assert.equal(at(paint, key), at(FIRST, key));
});

test('a wider colour takes the place of the narrower ones that it covers, and only of those', () => {
  const few = painting(painting(FIRST, 'L_body_shell', 'half', RED), 'R_body_shell', 'one', { colour: '#1f5fbf' });
  const both = painting(few, 'R_body_shell', 'both', { colour: '#f1f1ee' });
  assert.deepEqual(SHELLS.map((one) => at(both, one)), ['#f1f1ee', '#f1f1ee']);
  const right = painting(few, 'R_body_shell', 'half', { colour: '#f1f1ee' });
  assert.deepEqual(SHELLS.map((one) => at(right, one)), ['#c3272b', '#f1f1ee']);
  // one ball is black from the start
  assert.deepEqual(['L_ball', 'R_ball'].map((one) => at(painting(FIRST, 'R_ball', 'both', RED), one)), ['#c3272b', '#c3272b']);
});

test('what gets the colour is what lights up for it', () => {
  const pieces = ['L_body_shell', 'R_body_shell', 'R_body_tray', 'L_R1_C1', 'R_R1_C1', 'R_R1_C2', 'R_ball', 'R_body_back', 'R_body_fascia'];
  for (const piece of pieces) for (const reach of ['both', 'half', 'one'] as const) {
    const after = painting(FIRST, piece, reach, { colour: '#123456' });
    for (const one of pieces) {
      // the baseplate has the front plate's until it has its own
      if (groupOf(one)?.id === 'back' && groupOf(piece)?.id === 'plate' && reach !== 'one') continue;
      assert.equal(at(after, one) === '#123456', isIn(piece, reach, one), `${piece} ${reach}: ${one}`);
    }
  }
});

test('the finish stays with a new colour, and the other way round', () => {
  const paint = painting(painting(FIRST, 'R_ball', 'both', { finish: 'Metallic' }), 'R_ball', 'both', RED);
  assert.deepEqual(coatOf(paint, 'R_ball'), { colour: '#c3272b', finish: 'Metallic' });
});

test('every group has a name in the list, and what differs is said', () => {
  const list = listOf(painting(painting(FIRST, 'R_body_shell', 'half', RED), 'L_R1_C1', 'one', { colour: '#123456' }), (piece) => `<${piece}>`).split('\n');
  assert.equal(list.length, GROUPS.length + 1);
  assert.equal(list[0], 'Top shell: left Light grey (#a9abb3), matte; right Red (#c3272b), matte');
  assert.ok(list.includes('  <L_R1_C1>: #123456, satin'));
  assert.ok(list.includes('Trackball: left #17171a, silk; right Beige (#c9b49a), silk'));
});

test('a keyboard keeps its own colours, and the default is none', () => {
  const navy = SCHEMES['Navy and gold']!;
  const used = using(using({}, 'one', navy), 'two', { shell: coat('#ffffff') });
  assert.deepEqual(Object.keys(used), ['one', 'two']);
  assert.ok(isSame(used.one!, navy));
  // as it comes back from the service
  assert.deepEqual(Object.keys(using(used, 'one', JSON.parse(JSON.stringify(FIRST)) as Paint)), ['two']);
  assert.deepEqual(printOf(undefined), { paint: FIRST, schemes: {}, colours: [], used: {} });
});

test('what is tried out is gone once it is over', () => {
  const navy = SCHEMES['Navy and gold']!;
  painted.try(navy);
  painted.wear({ shell: coat('#ffffff') });
  assert.equal(painted.get(), navy);
  painted.try(null);
  assert.equal(at(painted.get(), 'R_body_shell'), '#ffffff');
  painted.wear(FIRST);
});
