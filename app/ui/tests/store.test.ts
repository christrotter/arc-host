import assert from 'node:assert/strict';
import { test } from 'node:test';

import { Failed, type Heard, type Shell } from '../src/shell.ts';
import { share } from '../src/share.ts';
import { Store, boardsOf, deviceOf, isPedalStuck } from '../src/store.ts';

/** What the editor has a field for. */
const HERE = { layer: 'first', part: 'A' };
const editor = { sections: [{ tabs: [{ fields: [{ at: HERE }] }] }] };

/** A core that knows one kind of edit: a letter that's put at the end. What's saved is on the keyboard. */
class PretendService {
  keyboard = '';
  /** what another one has that isn't in use */
  spare = '';
  asked: Record<string, unknown>[] = [];
  looks = 0;
  newer: object | null = null;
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
        this[request.board === 'K1' ? 'keyboard' : 'spare'] += letters.map(({ letter }) => letter).join('');
        return {};
      }
      await null;
      if (request.do === 'settings' && (request.change as { folder?: string }).folder === '/nowhere') throw new Failed({ error: 'no such folder' });
      if (request.do !== 'look') return {};
      const saved = request.saved as unknown[];
      let changes = (request.changes as { letter: string }[]).slice(saved.length);
      const given = request.edit as { do: string; letter?: string; to?: string; at?: string } | undefined;
      const edit = given && { ...given, letter: given.letter ?? { new: 'N', rename: 'R' }[given.do] ?? '-' };
      if (edit?.letter === '!') throw new Failed({ error: 'not that one' });
      if (edit) changes = [...changes.filter(({ letter }) => letter[0] !== edit.letter[0]), { letter: edit.letter }];
      const layers = [{ name: 'first' }, { name: 'Draw' }, { name: 'Notes', matches: [{ name: 'Write' }] }];
      const { layer, open } = request;
      const name = edit?.do === 'new' ? 'NEW' : request.keycode;
      const keycode = name ? { name, suggested: 'HELLO', editor: { ...editor, remove: { edit: { do: 'remove', at: { keycode: name }, letter: 'gone' } } } } : null;
      return { layer: layer || 'first', layers, keycode: edit?.do === 'remove' ? null : keycode, editor: open && editor, changes, text: changes.map((c) => c.letter).join('') };
    },
    listen: async (heard: (heard: Heard) => void) => {
      this.heard = heard;
      heard({ event: 'here', status: this.status() });
    },
    lookForUpdate: async () => {
      this.looks++;
      if (this.newer instanceof Error) throw this.newer;
      return this.newer;
    },
  } as unknown as Shell;

  status(...more: object[]) {
    const board = { product: 'keyboard', id: 'K1', isActive: true, stage: 'ready', appLayer: 'Draw' };
    return { boards: [board, ...more], away: null, picked: null, settings: { app: {}, folder: null }, wled: { address: null }, copies: { trouble: null } };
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
  assert.deepEqual([store.get().wrong, store.get().notice?.text], [null, 'Not that one']);
  store.save();
  await settled();
  assert.deepEqual([service.keyboard, text()], ['', 'a?']);
  assert.equal(store.get().notice?.text, 'Save failed: it has a ?');
  service.heard({ event: 'gone' });
  type('b');
  await settled();
  assert.deepEqual([text(), store.get().notice?.text], ['a?', 'Can’t make changes: host service not running.']);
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

test('Undo leaves the editor open that the edit was made in', async () => {
  const { store, text, type } = await begin();
  store.openEditor({ part: 'A' });
  await settled();
  type('a');
  await settled();
  const seen: unknown[] = [];
  const stop = store.subscribe(() => seen.push(store.get().open));
  store.undo();
  await settled();
  stop();
  assert.equal(text(), '');
  assert.ok(seen.length > 0 && seen.every((open) => JSON.stringify(open) === '{"part":"A"}'), JSON.stringify(seen));
  // on another layer it closes, as its part isn't what the step was about
  store.show('Draw');
  store.openEditor({ part: 'A' });
  await settled();
  store.redo();
  await settled();
  assert.deepEqual([text(), store.get().page?.layer, store.get().open], ['a', 'first', null]);
});

test('a new app layer gets a free name and is on show, and so is one with another name', async () => {
  const { service, store } = await begin();
  const asked: Record<string, unknown>[] = [];
  service.shell.ask = ((ask) => async (request: Record<string, unknown>) => {
    if (request.edit) {
      asked.push(request);
      request = { ...request, edit: { letter: (request.edit as { do: string }).do } };
    }
    return ask(request as never);
  })(service.shell.ask) as never;
  store.add('Draw', { name: 'Draw' });
  await settled();
  assert.equal(store.get().layer, 'Draw 2');
  assert.ok(!('like' in (asked.at(-1)!.edit as object)));
  store.edit({ do: 'rename', at: { layer: 'Draw 2' }, to: 'Paint' });
  await settled();
  assert.equal(store.get().layer, 'Paint');
  store.undo();
  await settled();
  assert.equal(store.get().layer, 'Draw 2');
  // one that starts as another one is
  store.add('Mail', { name: 'Mail' }, 'Draw');
  await settled();
  assert.deepEqual(asked.at(-1)!.edit, { do: 'add', at: { layer: 'Mail' }, when: { match: [{ name: 'Mail' }] }, like: 'Draw' });
  // an app that has a layer already shows that
  store.add('Write', { name: 'Write' }, 'Draw');
  assert.deepEqual([store.get().layer, store.get().notice], ['Notes', { text: 'Write has a layer already. This is it.', isBad: false }]);
  assert.equal(asked.length, 3);
});

test('a keycode\'s menu is one step for Undo, and dropping it leaves nothing', async () => {
  const { service, store, text, type, kept } = await begin();
  const names = () => service.asked.filter((request) => request.do === 'look').map(({ edit }) => edit as { do: string; to?: string } | undefined);
  store.openEditor({ part: 'A' });
  type('a');
  await store.newKeycode('host', '');
  type('b');
  type('c');
  await settled();
  const { making, canUndo } = store.get();
  assert.deepEqual([text(), making?.name, making?.isNamed, canUndo], ['aNbc', 'NEW', false, false]);
  // neither a step nor a save gets in between, and what's half done isn't kept
  store.undo();
  store.save();
  store.discard();
  await settled();
  assert.equal(text(), 'aNbc');
  assert.equal((JSON.parse(kept.getItem('edits K1')!) as { changes: unknown[] }).changes.length, 1);
  store.dropKeycode();
  await settled();
  assert.deepEqual([text(), store.get().making, store.get().canUndo, store.get().open], ['a', null, true, { part: 'A' }]);

  await store.newKeycode('host', '');
  type('d');
  const given: string[] = [];
  await store.keepKeycode((name) => {
    given.push(name);
    type('k');
  });
  await settled();
  // it's called after what it does, as the user hasn't given it a name
  assert.deepEqual([names().find((edit) => edit?.do === 'rename')?.to, given, store.get().making], ['HELLO', ['HELLO'], null]);
  assert.ok(text().endsWith('k'));
  store.undo();
  await settled();
  assert.equal(text(), 'a');
  store.redo();
  await settled();
  assert.ok(text().endsWith('k'));
});

test('a keycode\'s menu goes when the user goes on to something else', async () => {
  const { store, text, type } = await begin();
  const elsewhere = [() => store.openTab('devices'), () => store.show('Draw'), () => store.openEditor(null), () => store.openEditor({ part: 'B' })];
  for (const go of elsewhere) {
    store.show('first');
    store.openEditor({ part: 'A' });
    await settled();
    store.openKeycode('ONE', 'host');
    await settled();
    assert.equal(store.get().page?.keycode?.name, 'ONE');
    type('x');
    go();
    await settled();
    assert.deepEqual([text(), store.get().making, store.get().canUndo], ['', null, false]);
  }
  // from the list of what isn't saved it's open by itself
  store.openTab('devices');
  store.goTo({ keycode: 'ONE' });
  await settled();
  assert.deepEqual([store.get().tab, store.get().making?.host, store.get().making?.isNew], ['keyboard', null, false]);
  await store.deleteKeycode();
  await settled();
  assert.deepEqual([text(), store.get().making, store.get().canUndo], ['gone', null, true]);
});

test('a name that can\'t be had keeps the menu open', async () => {
  const { service, store } = await begin();
  const ask = service.shell.ask;
  service.shell.ask = (async (request: Record<string, unknown>) => {
    if ((request.edit as { to?: string } | undefined)?.to === 'TAKEN') throw new Failed({ error: 'taken' });
    return ask(request as never);
  }) as never;
  await store.newKeycode('host', '');
  await store.nameKeycode('TAKEN');
  assert.deepEqual([store.get().making?.why, store.get().notice], ['taken', null]);
  await store.keepKeycode();
  assert.ok(store.get().making);
  await store.nameKeycode('FREE');
  assert.deepEqual([store.get().making?.why, store.get().making?.isNamed, store.get().making?.name], [null, true, 'FREE']);
  await store.keepKeycode();
  await settled();
  assert.equal(store.get().making, null);
});

test('a change that\'s taken back over another page shows nothing there', async () => {
  const { store, text, type } = await begin();
  type('t');
  store.openTab('metrics');
  type('x');
  await settled();
  store.openTab('settings');
  store.undo();
  await settled();
  assert.deepEqual([text(), store.get().tab], ['t', 'settings']);
});

test('a newer app is looked for once a day, unless the user has turned that off', async (t) => {
  t.mock.timers.enable({ apis: ['Date'], now: 1e12 });
  const { service, store } = await begin();
  const hours = async (count: number) => {
    for (let i = 0; i < count; i++) {
      t.mock.timers.tick(3600_000);
      service.heard({ event: 'hour' });
    }
    await null;
    await null;
  };
  assert.deepEqual([service.looks, store.get().update], [1, { newer: null, look: 'done' }]);
  service.newer = { version: '0.2.0', notes: '' };
  service.heard({ event: 'here', status: service.status() });
  await hours(23);
  assert.equal(service.looks, 1);
  await hours(1);
  assert.deepEqual([service.looks, store.get().update.newer?.version], [2, '0.2.0']);
  // a failure that nobody asked for isn't told, and what was found stays
  service.newer = new Error('no network');
  await hours(24);
  assert.deepEqual([service.looks, store.get().update.look, store.get().update.newer?.version], [3, 'none yet', '0.2.0']);
  await store.lookForUpdate();
  assert.deepEqual(store.get().update.look, { why: 'Error: no network' });
  store.set({ looksForUpdates: false });
  await hours(48);
  assert.equal(service.looks, 4);
  service.heard({ event: 'showUpdate' });
  assert.equal(store.get().tab, 'settings');
});

test('a pedal in its bootloader is on the page of devices, unless an install has words for it', async () => {
  const { service, store } = await begin();
  const hear = (inBootloader: boolean) => service.heard({ event: 'boards', ...service.status(), inBootloader });
  const install = (now: object | null, ended: object | null) => service.heard({ event: 'install', install: { now, ended } });
  hear(true);
  store.showDevice('pedal');
  assert.equal(deviceOf(store.get()), 'pedal');
  install({ product: 'pedals' }, null);
  assert.equal(isPedalStuck(store.get()), false);
  install(null, { product: 'pedals', isDone: false });
  assert.equal(isPedalStuck(store.get()), false);
  install(null, { product: 'keyboard', isDone: false });
  assert.equal(isPedalStuck(store.get()), true);
  hear(false);
  assert.equal((deviceOf(store.get()) as { id: string }).id, 'K1');
});

test('an install has the page of its board, also while that is in its bootloader', async () => {
  const { service, store } = await begin();
  const pedals = { product: 'pedals', id: 'P9', serial: 'P1', isActive: true, stage: 'ready', appLayer: null };
  service.heard({ event: 'boards', ...service.status(pedals) });
  store.showDevice('P9');
  service.heard({ event: 'install', install: { now: { board: 'P9', product: 'pedals' }, ended: null } });
  assert.equal((deviceOf(store.get()) as { id: string }).id, 'P9');
  service.heard({ event: 'boards', ...service.status() });
  service.heard({ event: 'install', install: { now: null, ended: { board: 'P9', product: 'pedals', isDone: false } } });
  assert.equal(deviceOf(store.get()), 'install');
  store.showDevice('K1');
  assert.equal((deviceOf(store.get()) as { id: string }).id, 'K1');
  store.showDevice('P9');
  assert.equal(deviceOf(store.get()), 'install');
});

test('each device has a page of its own, and Undo goes back to the one that the edit was on', async () => {
  const { service, store, text, type } = await begin();
  const pedals = { product: 'pedals', id: null, serial: 'P1', isActive: true, stage: 'starting', appLayer: null };
  const asked = () => service.asked.filter((request) => request.do === 'look').at(-1)!;
  service.heard({ event: 'boards', ...service.status(pedals) });
  store.openEditor({ part: 'A' });
  store.openTab('devices');
  await settled();
  // the keyboard's own, with what it's set to
  assert.deepEqual([(deviceOf(store.get()) as { id: string }).id, asked().open, store.get().page?.editor], ['K1', 'keyboard', editor]);
  type('a');
  await settled();
  store.showDevice('wled');
  await settled();
  assert.deepEqual([deviceOf(store.get()), asked().open], ['wled', 'wled']);
  type('b');
  await settled();
  // the pedals have nothing to set, also once they've said who they are
  store.showDevice('P1');
  service.heard({ event: 'boards', ...service.status({ ...pedals, stage: 'ready', id: 'P9' }) });
  store.showDevice('P9');
  await settled();
  assert.deepEqual([(deviceOf(store.get()) as { product: string }).product, asked().open, store.get().page?.editor], ['pedals', null, null]);
  store.undo();
  await settled();
  assert.deepEqual([text(), store.get().device, asked().open], ['a', 'wled', 'wled']);
  store.undo();
  await settled();
  assert.deepEqual([text(), store.get().device, asked().open], ['', null, 'keyboard']);
  // from the list of changes
  store.show('first');
  store.goTo({ keyboard: 'wled' });
  assert.deepEqual([store.get().tab, store.get().device], ['devices', 'wled']);
  store.goTo({ keyboard: true });
  assert.deepEqual([store.get().device, store.get().part, store.get().sought], [null, 'Config', { keyboard: true }]);
  // one that's unplugged stays, and what was picked and has gone makes way for it
  store.showDevice('P9');
  service.heard({ event: 'boards', boards: [], away: null, picked: null });
  assert.deepEqual(boardsOf(store.get()).map(({ id }) => id), ['K1']);
  assert.equal((deviceOf(store.get()) as { id: string }).id, 'K1');
});

test('a setting that the service refuses is put back', async () => {
  const { service, store } = await begin();
  const folder = () => store.get().status!.settings.folder;
  store.change({ folder: '/copies' });
  assert.equal(folder(), '/copies');
  await settled();
  store.change({ folder: '/nowhere' });
  assert.equal(folder(), '/nowhere');
  await settled();
  assert.deepEqual([folder(), store.get().notice?.text], ['/copies', 'No such folder']);
  store.set({ theme: '8-bit' });
  store.set({ appearance: 'dark' });
  assert.deepEqual(service.asked.at(-1), { do: 'settings', change: { app: { theme: '8-bit', appearance: 'dark' } } });
  service.heard({ event: 'settings', settings: { app: {}, folder: null } });
  service.heard({ event: 'wled', wled: { address: 'desk', state: 'error', why: 'it is off' } });
  service.heard({ event: 'copies', copies: { trouble: 'the disk is full' } });
  const { settings, wled, copies } = store.get().status!;
  assert.deepEqual([settings.app, wled.state, copies.trouble], [{}, 'error', 'the disk is full']);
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

test('an install and a build say how they go, and a new half has a page only where firmware is built', async () => {
  const { service, store } = await begin();
  const told = store.get().told;
  service.heard({ event: 'install', install: { now: { board: 'K1', words: 'Checking' }, ended: null } });
  assert.equal(store.get().status!.install.now!.words, 'Checking');
  assert.ok(store.get().told > told, 'what is on the board is asked for again');
  service.heard({ event: 'writingOther', board: 'K1', step: 'sending', done: 1, of: 4 });
  assert.equal(store.get().written, 0.25);

  service.heard({ event: 'building', building: { product: 'keyboard', isRunning: true, trouble: null, lines: [] } });
  for (let i = 0; i < 250; i++) service.heard({ event: 'buildLine', line: `line ${i}` });
  const { lines } = store.get().status!.building;
  assert.deepEqual([lines.length, lines.at(-1)], [200, 'line 249']);

  store.showDevice('bare');
  assert.notEqual(deviceOf(store.get()), 'bare');
  service.heard({ event: 'settings', settings: { app: {}, folder: null, firmware: '/some/where' } });
  assert.equal(deviceOf(store.get()), 'bare');
});

const SPARE = { product: 'keyboard', id: 'K2', isActive: false, stage: 'ready', appLayer: null };

test('a keyboard that is not in use can be changed and saved to', async () => {
  const { service, store, text, type, kept } = await begin();
  service.heard({ event: 'boards', ...service.status(SPARE) });
  type('a');
  await settled();
  store.showDevice('K2');
  await settled();
  assert.deepEqual([store.get().board?.id, text(), store.isThere(), !!store.get().page?.editor], ['K2', '', true, true]);
  type('b');
  await settled();
  // it stays on show on the other pages, whatever the service says meanwhile
  store.openTab('keyboard');
  service.heard({ event: 'boards', ...service.status({ ...SPARE, stage: 'restarting' }) });
  service.heard({ event: 'boards', ...service.status(SPARE) });
  await settled();
  assert.deepEqual([store.get().board?.id, text()], ['K2', 'b']);
  store.save();
  await settled();
  assert.deepEqual([service.keyboard, service.spare, text()], ['', 'b', '']);
  // Undo is its own too
  store.showDevice('K1');
  await settled();
  assert.deepEqual([store.get().board?.id, text(), kept.all.size], ['K1', 'a', 1]);
  store.undo();
  await settled();
  assert.deepEqual([store.get().board?.id, text(), store.get().canUndo], ['K1', '', false]);
});

test('an edit goes to the keyboard that it was made on, also if another one is on show by then', async () => {
  const { service, store, text, type, kept } = await begin();
  service.heard({ event: 'boards', ...service.status(SPARE) });
  store.openTab('devices');
  type('a');
  type('b');
  store.showDevice('K2');
  type('c');
  await settled();
  assert.equal(text(), 'c');
  assert.match(kept.all.get('edits K1')!, /"a".*"b"/);
  store.showDevice('K1');
  await settled();
  assert.equal(text(), 'ab');

  // and a save that's asked for, or still running
  service.hold();
  store.save();
  store.showDevice('K2');
  await settled();
  type('d');
  await settled();
  service.letGo!();
  await settled();
  assert.deepEqual([service.keyboard, service.spare, text(), store.get().isSaving], ['ab', '', 'cd', false]);
  store.undo();
  store.showDevice('K1');
  await settled();
  assert.equal(text(), '');
  store.showDevice('K2');
  await settled();
  assert.equal(text(), 'c');
});

test('the one in use is on show again once the other is unplugged, and stays while the user goes on with it', async () => {
  const { service, store } = await begin();
  const on = () => store.get().board?.id;
  const plug = async (...more: object[]) => {
    service.heard({ event: 'boards', ...service.status(...more) });
    await settled();
  };
  await plug(SPARE);
  store.showDevice('K2');
  await plug();
  assert.equal(on(), 'K1');
  await plug(SPARE);
  assert.equal(on(), 'K2', 'its page is still open');
  store.openTab('keyboard');
  await plug();
  await plug(SPARE);
  assert.equal(on(), 'K1');
});

test('a few keys are edited, copied and pasted together', async () => {
  const service = new PretendService();
  const store = new Store(service.shell as unknown as Shell, null);
  await store.start();
  await settled();
  const edits = () => service.asked.flatMap(({ do: what, edit }) => (what === 'look' && edit ? [edit as Record<string, unknown>] : []));
  store.choose(['A', 'B']);
  store.openEditor({ part: 'A' });
  await settled();
  store.edit({ do: 'set', at: HERE, letter: 'x' });
  await settled();
  assert.deepEqual(edits().at(-1), { do: 'each', at: HERE, parts: ['A', 'B'], edit: { do: 'set', at: HERE, letter: 'x' } });
  store.undo();
  await settled();
  assert.equal(store.get().canUndo, false, 'all of it was one step');

  store.copy();
  store.paste();
  await settled();
  assert.deepEqual(edits().at(-1), { do: 'paste', from: 'first', to: 'first', parts: [['A', 'A'], ['B', 'B']] });
  store.choose(['C']);
  const before = edits().length;
  store.paste();
  await settled();
  assert.equal(edits().length, before, 'two don’t go on one');
  assert.match(store.get().notice!.text, /2 keys copied/);
  store.copy();
  store.choose(['A', 'B']);
  store.paste();
  await settled();
  assert.deepEqual(edits().at(-1)!.parts, [['C', 'A'], ['C', 'B']]);

  store.openEditor({ part: 'D' });
  await settled();
  assert.deepEqual(store.get().chosen, [], 'another one is opened by itself');
  store.edit({ do: 'set', at: { layer: 'first', part: 'D' }, letter: 'y' });
  await settled();
  assert.equal(edits().at(-1)!.do, 'set');
});
