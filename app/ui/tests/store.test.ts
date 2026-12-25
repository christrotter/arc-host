import assert from 'node:assert/strict';
import { test } from 'node:test';

import { Failed, type Heard, type Shell } from '../src/shell.ts';
import { share } from '../src/share.ts';
import { Store } from '../src/store.ts';

/** What the editor has a field for. */
const HERE = { layer: 'first', part: 'A' };
const editor = { sections: [{ tabs: [{ fields: [{ at: HERE }] }] }] };

/** A core that knows one kind of edit: a letter that's put at the end. What's saved is on the keyboard. */
class PretendService {
  keyboard = '';
  asked: Record<string, unknown>[] = [];
  heard: (heard: Heard) => void = () => {};
  /** holds the answers back until it's called */
  letGo: (() => void) | null = null;
  #held: Promise<void> | null = null;

  hold() {
    this.#held = new Promise((done) => (this.letGo = done));
  }

  shell = {
    ask: async (request: Record<string, unknown>) => {
      this.asked.push(request);
      if (request.do === 'save') {
        await this.#held;
        const letters = request.changes as { letter: string }[];
        if (letters.some(({ letter }) => letter === '?')) throw new Failed({ error: 'it has a ?' });
        this.keyboard += letters.map(({ letter }) => letter).join('');
        return {};
      }
      await null;
      if (request.do !== 'look') return {};
      const saved = request.saved as unknown[];
      let changes = (request.changes as { letter: string }[]).slice(saved.length);
      const edit = request.edit as { letter: string; at?: string } | undefined;
      if (edit?.letter === '!') throw new Failed({ error: 'not that one' });
      if (edit) changes = [...changes.filter(({ letter }) => letter[0] !== edit.letter[0]), { letter: edit.letter }];
      const layers = [{ name: 'first' }, { name: 'Draw' }];
      return { layer: request.layer || 'first', layers, editor: request.open && editor, changes, text: changes.map((c) => c.letter).join('') };
    },
    listen: async (heard: (heard: Heard) => void) => {
      this.heard = heard;
      heard({ event: 'here', status: this.status() });
    },
  } as unknown as Shell;

  status(...more: object[]) {
    const board = { product: 'keyboard', id: 'K1', isActive: true, stage: 'ready', appLayer: 'Draw' };
    return { boards: [board, ...more], away: null, picked: null, settings: { app: {} } };
  }
}

const settled = () => new Promise((done) => setTimeout(done, 5));

class Kept {
  all = new Map<string, string>();
  getItem = (name: string) => this.all.get(name) ?? null;
  setItem = (name: string, value: string) => void this.all.set(name, value);
  removeItem = (name: string) => void this.all.delete(name);
}

async function begin(kept = new Kept()) {
  const service = new PretendService();
  const store = new Store(service.shell, kept);
  await store.start();
  await settled();
  const text = () => (store.get().page as unknown as { text: string }).text;
  const type = (letter: string, stroke?: string) => store.edit({ do: 'type', letter }, stroke);
  return { service, store, text, type, kept };
}

test('edits go in one after another, and Undo takes them back', async () => {
  const { service, store, text, type } = await begin();
  type('a');
  type('b');
  await settled();
  assert.equal(text(), 'ab');
  type('c');
  store.undo(); // while it's still on its way
  await settled();
  assert.equal(text(), 'ab');
  store.undo();
  store.redo();
  store.undo();
  await settled();
  assert.deepEqual([text(), store.get().canUndo, store.get().canRedo], ['a', true, true]);
  type('d');
  await settled();
  assert.deepEqual([text(), store.get().canRedo], ['ad', false]);
  store.discard();
  await settled();
  assert.equal(text(), '');
  store.undo();
  await settled();
  assert.equal(text(), 'ad');
  assert.equal(service.keyboard, '');
});

test('what a slider goes through is one step, and is not all asked for', async () => {
  const { service, store, text, type } = await begin();
  type('a');
  await settled();
  const before = service.asked.length;
  for (let i = 1; i <= 50; i++) type(`s${i}`, 'slider');
  await settled();
  assert.equal(text(), 'as50');
  assert.ok(service.asked.length - before <= 3);
  type('s60', 'slider');
  await settled();
  store.undo();
  await settled();
  assert.equal(text(), 'a');
  // a second time at it is another step
  type('s1', 'slider');
  store.endStroke();
  type('s2', 'slider');
  store.undo();
  await settled();
  assert.equal(text(), 'as1');
});

test('edits can be made while others are saved, and Undo goes on behind a save', async () => {
  const { service, store, text, type } = await begin();
  type('a');
  service.hold();
  store.save();
  await settled();
  assert.equal(store.get().isSaving, true);
  type('b');
  await settled();
  assert.equal(service.asked.at(-1)!.isSaving, true, 'the core leaves what is being saved in the list');
  store.save(); // one at a time
  service.letGo!();
  await settled();
  assert.deepEqual([service.keyboard, text(), store.get().isSaving], ['a', 'b', false]);
  store.undo();
  store.undo();
  await settled();
  const last = service.asked.at(-1)!;
  assert.deepEqual([last.changes, last.saved], [[], [{ letter: 'a' }]], 'the core is told what was saved since');
});

test('a save or an edit that goes wrong says why, and nothing is lost', async () => {
  const { service, store, text, type } = await begin();
  store.openEditor({ part: 'A' });
  type('a');
  store.edit({ do: 'type', letter: '!', at: HERE });
  await settled();
  assert.deepEqual([text(), store.get().wrong?.why, store.get().notice], ['a', 'not that one', null]);
  type('?');
  await settled();
  assert.equal(store.get().wrong, null);
  // there's no field for it on show
  type('!');
  await settled();
  assert.deepEqual([store.get().wrong, store.get().notice?.text], [null, 'not that one']);
  store.save();
  await settled();
  assert.deepEqual([service.keyboard, text()], ['', 'a?']);
  assert.equal(store.get().notice?.text, 'Not saved: it has a ?');
  service.heard({ event: 'gone' });
  type('b');
  await settled();
  assert.deepEqual([text(), store.get().notice?.text], ['a?', 'Nothing can be changed while the service isn’t running.']);
});

test('Undo and Redo show the layer that the edit was on', async () => {
  const { store, text, type } = await begin();
  type('a');
  store.endStroke();
  await settled();
  store.show('Draw');
  await settled();
  type('b');
  await settled();
  store.show('first');
  store.undo();
  await settled();
  assert.deepEqual([text(), store.get().page?.layer], ['a', 'Draw']);
  store.undo();
  await settled();
  assert.deepEqual([text(), store.get().page?.layer], ['', 'first']);
  store.redo();
  store.redo();
  await settled();
  assert.deepEqual([text(), store.get().page?.layer], ['ab', 'Draw']);
});

test('a new app layer gets a free name and is on show, and so is one with another name', async () => {
  const { service, store } = await begin();
  service.shell.ask = ((ask) => async (request: Record<string, unknown>) => {
    if (request.edit) request = { ...request, edit: { letter: (request.edit as { do: string }).do } };
    return ask(request as never);
  })(service.shell.ask) as never;
  store.add('Draw', [{ name: 'Draw' }]);
  await settled();
  assert.equal(store.get().layer, 'Draw 2');
  store.edit({ do: 'rename', name: 'Draw 2', to: 'Paint' });
  await settled();
  assert.equal(store.get().layer, 'Paint');
  store.undo();
  await settled();
  assert.equal(store.get().layer, 'Draw 2');
});

test('edits stay with their keyboard while it is unplugged, and when the app is closed', async () => {
  const { service, store, text, type, kept } = await begin();
  type('a');
  await settled();
  service.heard({ event: 'boards', boards: [], away: null, picked: null });
  await settled();
  assert.deepEqual([text(), store.isThere()], ['a', false]);
  const other = { product: 'keyboard', id: 'K2', isActive: true, stage: 'ready', appLayer: null };
  service.heard({ event: 'boards', boards: [other], away: null, picked: null });
  await settled();
  assert.equal(text(), '');
  service.heard({ event: 'boards', ...service.status() });
  await settled();
  assert.deepEqual([text(), store.isThere()], ['a', true]);

  const again = await begin(kept);
  assert.equal(again.text(), 'a');
  again.store.discard();
  await settled();
  assert.equal(kept.all.size, 0);
});

test('the page follows the layer, the service and the app in front', async () => {
  const { service, store } = await begin();
  assert.equal(store.get().layer, 'first');
  store.show('second');
  store.show('third');
  await settled();
  assert.equal(store.get().page?.layer, 'third');
  service.heard({ event: 'opened' });
  await settled();
  assert.equal(store.get().page?.layer, 'Draw');
  store.openEditor('layer');
  service.heard({ event: 'opened' });
  service.heard({ event: 'gone' });
  await settled();
  assert.equal(store.isThere(), false);
  const before = service.asked.length;
  service.heard({ event: 'setup', board: 'K1' });
  await settled();
  assert.equal(service.asked.length, before);
  service.heard({ event: 'here', status: service.status() });
  await settled();
  assert.deepEqual([store.get().page?.layer, store.get().page?.editor], ['Draw', editor]);
});

test('what has not changed is the same object as before', () => {
  const before = { parts: { a: { caps: [{ text: 'A' }] }, b: { caps: [] } }, title: 'NAV', editor: null };
  const same = structuredClone(before);
  assert.equal(share(before, same), before);
  const other = structuredClone(before) as unknown as { parts: Record<string, { caps: unknown[] }> };
  other.parts.b!.caps.push(1);
  const shared = share(before, other);
  assert.deepEqual(shared, other);
  assert.equal(shared.parts.a, before.parts.a);
  assert.notEqual(shared.parts.b, before.parts.b);
  assert.deepEqual(share({ a: 1 }, {}), {});
  assert.deepEqual(share({ a: undefined }, { b: undefined }), { b: undefined });
  assert.deepEqual(share([1, 2], [1]), [1]);
});
