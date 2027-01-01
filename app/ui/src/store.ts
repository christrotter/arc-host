// What the page knows, and what it does with the user's edits. The core makes the page for a list of changes: this keeps
// that list, with the ones before it for Undo, and asks for one page after another.

import { share } from './share.ts';
import { Failed, type Heard, type Newer, type Shell } from './shell.ts';
import type { Palette } from './theme/format.ts';
import type { Themes } from './theme/wear.ts';
import type { About, AppSettings, At, Board, Change, Edit, Found, Look, Match, Open, Status } from './types.ts';
import { alone } from './words.ts';

/** Unsaved changes, and what has been saved since the list was made. */
interface Edits {
  changes: Change[];
  saved: Change[];
}

/** The window's pages. */
export type TabName = 'keyboard' | 'devices' | 'trackball' | 'metrics' | 'settings' | 'developer';

/** What's on show. */
interface Where {
  tab: TabName;
  layer: string;
  device: string | null;
  /** which tab of the device's page */
  part: Part;
}

/** `Haptic` is the second half of `Config`. */
export type Part = 'Firmware' | 'Config' | 'Haptic' | 'Other';

/** A keycode that's open in its menu. What's done there counts once the user says so, and is one step for Undo then. */
export interface Making {
  /** the input that it's for, or null if it's open by itself */
  host: string | null;
  /** null until the core has made it */
  name: string | null;
  isNew: boolean;
  /** the user has given it its name, so that stays */
  isNamed: boolean;
  /** why it can't have the name that was typed last */
  why: string | null;
}

/** What Undo takes back and Redo does again, and what was on show before and after it. */
interface Step {
  before: Edits;
  after: Edits;
  from: Where;
  to: Where;
}

/** A keyboard's edits: they stay with it while it's unplugged. */
interface Desk {
  now: Edits;
  undo: Step[];
  redo: Step[];
}

export interface State {
  /** whether the service answers */
  service: 'unknown' | 'here' | 'gone';
  status: Status | null;
  /** the keyboard on show, which gets the edits. It doesn't have to be the one in use */
  board: Board | null;
  tab: TabName;
  layer: string;
  /** what's open on the layer */
  open: Open | null;
  making: Making | null;
  /** the keys that are picked together, by their names, in the order that they're in on the keyboard */
  chosen: string[];
  /** what's copied: those keys on that layer, as they are once they're pasted */
  copied: { layer: string; parts: string[] } | null;
  /** the one on the page of devices, by [`keyOf`], or `wled`, or `bare` for a new half. The keyboard if it's null */
  device: string | null;
  part: Part;
  /** which tab of its own each of the other pages has open, if the user has picked one */
  tabs: Partial<Record<TabName, string>>;
  /** a setting that the user wants to see, which is on one of the tabs */
  sought: At | null;
  page: Look | null;
  /** why there's no page, or no newer one */
  trouble: string | null;
  /** what the last edit did wrong, by the place that it was for */
  wrong: { at: string; why: string } | null;
  about: About | null;
  /** goes up each time that the service says something about the boards, for what's asked about them */
  told: number;
  /** the same for what's recorded of the trackballs */
  rolled: number;
  canUndo: boolean;
  canRedo: boolean;
  isSaving: boolean;
  /** how much of it is on the keyboard, 0 to 1 */
  progress: number;
  /** the same for the half that the keyboard writes during an install */
  written: number;
  /** a newer app, and how the last look for one went */
  update: { newer: Newer | null; look: 'none yet' | 'looking' | 'done' | { why: string } };
  /** what the window can look like, once that's been read */
  themes: Themes | null;
  /** a palette that's being made, which is on the page until it's saved or left */
  draft: Palette | null;
  /** something to tell the user until they've seen it */
  notice: { text: string; isBad: boolean } | null;
}

/**
 * What's waiting its turn: an edit, or something else that's done to the lists. Edits with the same stroke are one step
 * for Undo: a slider's, or a word's that's typed.
 */
type Job = Wanted | { act: () => void };

interface Wanted {
  /** the keyboard that it's for: another one can be on show before its turn comes */
  board: Board | null;
  edit: Edit;
  stroke: string | null;
  /** hears why it can't be done, or null once it is */
  done?: (why: string | null) => void;
}

const MOST_STEPS = 200;
const DAY = 24 * 3600 * 1000;
/** How many lines of a build are kept, as the service does. */
const MOST_LINES = 200;

/** The pages with something on them that can be edited. */
const EDITED: TabName[] = ['keyboard', 'devices', 'trackball'];

/** What a board is known by, also while it hasn't said who it is. */
export const keyOf = ({ id, serial }: Board) => id ?? serial;

/** The boards that there are, with the keyboard on show also while it's unplugged. Each one keeps its place in the list. */
export function boardsOf({ status, board }: State): Board[] {
  const all = status?.boards ?? [];
  const isMissing = !!board && !all.some(({ id }) => id === board.id);
  const placeOf = (one: Board) => `${one.product === 'keyboard' ? 0 : 1} ${one.serial}`;
  return [...(isMissing ? [board] : []), ...all].sort((a, b) => (placeOf(a) < placeOf(b) ? -1 : 1));
}

const keyboardsOf = (all: Board[]) => all.filter(({ product }) => product === 'keyboard');

/** Whether it has to be said which keyboard something's about. */
export const hasSeveral = (state: State) => keyboardsOf(boardsOf(state)).length > 1;

/** Its name and its ID. */
export const nameOf = (board: Board) => `${board.name} (${keyOf(board).slice(0, 8)})`;

/** With two keyboards it takes more than the name. */
export const titleOf = (board: Board, state: State) =>
  board.product === 'keyboard' && hasSeveral(state) ? nameOf(board) : board.name;

/** Whether a pedal is in its bootloader and nothing will come of it. An install that runs or has failed has its own words. */
export function isPedalStuck({ status }: State): boolean {
  const { now, ended } = status?.install ?? {};
  return !!status?.inBootloader && now?.product !== 'pedals' && !(ended?.product === 'pedals' && !ended.isDone);
}

/** The install that runs, or how the last one ended, and whether its board is in its bootloader, so it isn't in the list. */
export function installOf(state: State) {
  const { now = null, ended = null } = state.status?.install ?? {};
  const run = now ?? ended;
  return run && { now, ended: now ? null : ended, board: run.board, name: run.name, isAway: !boardsOf(state).some(({ id }) => id === run.board) };
}

/** What the page of devices is about: what's picked, as long as it's there. `install` is for a board in its bootloader. */
export function deviceOf(state: State): Board | 'wled' | 'bare' | 'pedal' | 'install' {
  const { board, device } = state;
  const all = boardsOf(state);
  if (device === 'wled') return 'wled';
  if (device === 'bare' && state.status?.settings.firmware) return 'bare';
  if (device === 'pedal' && isPedalStuck(state)) return 'pedal';
  const install = installOf(state);
  if (install?.isAway && (device === install.board || (!device && !board))) return 'install';
  return all.find((one) => keyOf(one) === device) ?? all.find(({ id }) => id === board?.id) ?? all[0] ?? 'wled';
}

export class Store {
  #state: State = {
    service: 'unknown', status: null, board: null, tab: 'keyboard', layer: '', open: null, making: null, chosen: [], copied: null, device: null, part: 'Firmware', tabs: {}, sought: null,
    page: null, trouble: null, wrong: null, about: null, told: 0, rolled: 0, canUndo: false, canRedo: false, isSaving: false,
    progress: 0, written: 0, notice: null, themes: null, draft: null, update: { newer: null, look: 'none yet' },
  };
  #listeners = new Set<() => void>();
  #desks = new Map<string, Desk>();
  /** the keyboard that the user picked to be on show, by its id. Without one it's the one in use */
  #chosen: string | null = null;
  /** the keyboard that a save runs for */
  #saving: string | null = null;
  #shell: Shell;
  #keep: Pick<Storage, 'getItem' | 'setItem' | 'removeItem'> | null;
  #jobs: Job[] = [];
  /** how it was before the keycode's menu was opened */
  #before: { id: string; edits: Edits } | null = null;
  /** the menu's done, and what it has made is on its way to the key */
  #isEnding = false;
  /** what the last edit was part of */
  #stroke: string | null = null;
  #isStale = false;
  #isBusy = false;
  /** the board that `about` is for, and whether it could have changed */
  #about: { board: string; isStale: boolean } | null = null;
  #isAskingAbout = false;
  /** when a newer app was last looked for */
  #lookedAt = -Infinity;

  constructor(shell: Shell, keep: Pick<Storage, 'getItem' | 'setItem' | 'removeItem'> | null = null) {
    this.#shell = shell;
    this.#keep = keep;
  }

  get = () => this.#state;

  subscribe = (listener: () => void) => {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  };

  #set(some: Partial<State>) {
    this.#state = { ...this.#state, ...some };
    this.#listeners.forEach((listener) => listener());
  }

  start = () => this.#shell.listen(this.hear);

  hear = (heard: Heard) => {
    const { status } = this.#state;
    switch (heard.event) {
      case 'here':
        this.#set({ service: 'here' });
        this.#useStatus(heard.status as Status);
        this.#refresh();
        this.#lookDaily();
        return;
      case 'hour':
        this.#lookDaily();
        return;
      case 'showUpdate':
        this.openTab('settings');
        return;
      case 'failed':
        this.tell(String(heard.why));
        return;
      case 'gone':
        this.#set({ service: 'gone', isSaving: false });
        return;
      case 'opened':
        this.#showFront();
        return;
    }
    if (!status) return;
    switch (heard.event) {
      case 'boards': {
        const { boards, away, picked, inBootloader } = heard as unknown as Status;
        this.#set({ told: this.#state.told + 1 });
        this.#useStatus({ ...status, boards, away, picked, inBootloader });
        return;
      }
      case 'front':
      case 'settings':
      case 'wled':
      case 'copies':
      case 'building':
      case 'bare':
        this.#set({ status: { ...status, [heard.event]: heard[heard.event] } });
        return;
      case 'trackball':
        if (heard.board === this.#state.board?.id) this.#set({ rolled: this.#state.rolled + 1 });
        return;
      case 'install':
        this.#set({ status: { ...status, install: heard.install as Status['install'] }, told: this.#state.told + 1 });
        return;
      case 'buildLine': {
        const { building } = status;
        const lines = [...building.lines, String(heard.line)].slice(-MOST_LINES);
        this.#set({ status: { ...status, building: { ...building, lines } } });
        return;
      }
      case 'writingOther':
        this.#set({ written: Number(heard.done) / Math.max(1, Number(heard.of)) });
        return;
      case 'saved':
        this.#set({ told: this.#state.told + 1 });
        return;
      case 'setup':
        this.#set({ told: this.#state.told + 1 });
        if (this.#about) this.#about.isStale = true;
        // a save's own comes just before its answer, which says more
        if (heard.board === this.#state.board?.id && heard.board !== this.#saving) this.#refresh();
        return;
      case 'moved':
        if (heard.board === this.#saving) this.#set({ progress: Number(heard.done) / Number(heard.of) });
        return;
      case 'pushed': {
        const boards = status.boards.map((one) => (one.id === heard.board ? { ...one, appLayer: heard.layer as string } : one));
        this.#set({ status: { ...status, boards } });
        return;
      }
    }
  };

  #useStatus(status: Status) {
    const before = this.#state.board;
    const board = this.#boardOn(status, this.#where());
    // one that's unplugged stays on show
    if (!board) {
      this.#set({ status, trouble: this.#state.page ? null : this.#state.trouble });
      return;
    }
    const isOther = board.id !== before?.id;
    const opened = this.#opened();
    this.#set({ status, board });
    if (isOther) this.#turnTo(board);
    // it's read by now, or another one, or the pedals have come, which know other keycodes, or gone while they were on show
    const isRead = board.stage === 'ready' && before?.stage !== 'ready';
    if (isOther || isRead || !this.#state.page || this.#opened() !== opened) this.#refresh();
    if (this.#about) this.#about.isStale = true;
  }

  /**
   * The keyboard on show: the one whose page it is, then the one that the user picked before, then the one in use. One
   * that's unplugged comes back on show only if its page is still open, not under somebody who has gone on with another.
   */
  #boardOn(status: Status, { tab, device }: Where): Board | null {
    const keyboards = keyboardsOf(status.boards).filter(({ id }) => id);
    const its = (id: string | null | undefined) => (id ? keyboards.find((one) => one.id === id) : undefined);
    const paged = tab === 'devices' ? its(device) : undefined;
    const before = this.#state.board?.id;
    const chosen = before === this.#chosen ? its(before) : undefined;
    return paged ?? chosen ?? keyboards.find((one) => one.isActive) ?? its(before) ?? keyboards[0] ?? null;
  }

  /** Puts another keyboard on show, with its own edits. */
  #turnTo(board: Board) {
    this.dropKeycode();
    this.#about = null;
    this.#stroke = null;
    this.#set({ board, page: null, open: null, about: null, wrong: null, trouble: null, chosen: [], copied: null });
    this.#showSteps();
  }

  /** Whether a keyboard is there that can be saved to. */
  isThere = () => {
    const { service, status, board } = this.#state;
    return service === 'here' && !!status?.boards.some((one) => one.id === board?.id && one.stage === 'ready');
  };

  #desk(id = this.#state.board?.id ?? ''): Desk {
    let desk = this.#desks.get(id);
    if (!desk) {
      desk = { now: this.#kept(id) ?? { changes: [], saved: [] }, undo: [], redo: [] };
      this.#desks.set(id, desk);
    }
    return desk;
  }

  /** Edits from before the app was closed. */
  #kept(id: string): Edits | null {
    try {
      const kept = JSON.parse(this.#keep?.getItem(`edits ${id}`) ?? 'null') as Edits | null;
      return kept && Array.isArray(kept.changes) && Array.isArray(kept.saved) ? kept : null;
    } catch {
      return null;
    }
  }

  #showSteps(id = this.#state.board?.id ?? '') {
    const { now: last, undo, redo } = this.#desk(id);
    const before = this.#before?.id === id ? this.#before.edits : null;
    const now = before ?? last;
    if (id === this.#state.board?.id) this.#set({ canUndo: !before && undo.length > 0, canRedo: !before && redo.length > 0 });
    const name = `edits ${id}`;
    if (now.changes.length > 0) this.#keep?.setItem(name, JSON.stringify(now));
    else this.#keep?.removeItem(name);
  }

  // ---- what's on show

  #where = (): Where => {
    const { tab, layer, device, part } = this.#state;
    return { tab, layer, device, part };
  };

  /** What the editor is for: what the user has opened on the boards, or the device on show if it has settings. */
  #opened(): Open | 'keyboard' | 'wled' | 'motion' | null {
    if (this.#state.tab === 'trackball') return 'motion';
    if (this.#state.tab !== 'devices') return this.#state.open;
    const on = deviceOf(this.#state);
    return on === 'wled' ? 'wled' : typeof on === 'string' ? null : on.id === this.#state.board?.id ? 'keyboard' : null;
  }

  /** Shows something else, with nothing open on it. */
  #go(some: Partial<Where>) {
    this.dropKeycode();
    const before = this.#where();
    const next = { ...before, ...some };
    if (JSON.stringify(next) === JSON.stringify(before) && !this.#state.open) return;
    this.#stroke = null;
    const { page } = this.#state;
    const isOther = next.tab !== before.tab || next.device !== before.device;
    this.#set({ ...next, open: null, wrong: null, sought: null, ...(isOther && page && { page: { ...page, editor: null } }) });
    const { status, board } = this.#state;
    const paged = next.tab === 'devices' && status?.boards.find((one) => one.product === 'keyboard' && one.id === next.device);
    if (paged) {
      // whoever goes back to the one in use goes on with whichever that is
      this.#chosen = paged.isActive ? null : paged.id;
      if (paged.id !== board?.id) this.#turnTo(paged);
    }
    this.#refresh();
  }

  openTab = (tab: TabName) => this.#go({ tab });
  /** One of the page's own tabs. */
  openTabOf = (tab: TabName, name: string) => {
    this.#set({ tabs: { ...this.#state.tabs, [tab]: name } });
    this.openTab(tab);
  };
  show = (layer: string) => this.#go({ tab: 'keyboard', layer });
  /** The keyboard's page if it's null. */
  showDevice = (device: string | null) => this.#go({ tab: 'devices', device });
  showPart = (part: Part) => this.#go({ part });

  /** Puts another keyboard on show, until the user picks one again. */
  turnTo = (board: Board) => {
    this.#chosen = board.isActive ? null : board.id;
    if (board.id === this.#state.board?.id) return;
    this.#turnTo(board);
    this.#refresh();
  };

  /** What fits what was typed, with the changes that aren't saved. */
  find = (text: string): Promise<Found[]> => {
    const { board } = this.#state;
    if (!board?.id) return Promise.resolve([]);
    const { changes, saved } = this.#desk(board.id).now;
    return this.#shell.ask<Found[]>({ do: 'find', board: board.id, text, changes, saved });
  };

  /** Goes to what's at a place. */
  goTo = ({ layer, part, field, keycode, keyboard, template }: At) => {
    if (keycode) return this.openKeycode(keycode);
    if (keyboard === 'wled') return this.showDevice('wled');
    if (keyboard === 'recordMotion') return this.openTabOf('trackball', 'Overview');
    if (keyboard || template) {
      this.#go({ tab: 'devices', device: null, part: template ? 'Firmware' : 'Config' });
      return this.#set({ sought: keyboard ? { keyboard } : null });
    }
    this.show(layer!);
    this.openEditor(part ? { part } : field === 'trackball' ? { ball: 'left' } : 'layer');
  };

  openEditor = (open: Open | null) => {
    this.dropKeycode();
    this.#stroke = null;
    // one that isn't among them is opened by itself
    if (open && !(open !== 'layer' && 'part' in open && this.#state.chosen.includes(open.part))) this.choose([]);
    this.#set({ open, wrong: null, ...(open === null && this.#state.page && { page: { ...this.#state.page, editor: null } }) });
    if (open) this.#refresh();
  };

  /** The layer of the app that was in front, for a window that's just been opened. */
  #showFront() {
    const layer = this.#state.board && this.#state.status?.boards.find((one) => one.id === this.#state.board?.id)?.appLayer;
    if (layer && this.#state.tab === 'keyboard' && !this.#state.open) this.show(layer);
  }

  // ---- edits

  /** Picks some keys together, in place of those that were. */
  choose = (chosen: string[]) => (chosen.length > 0 || this.#state.chosen.length > 0) && this.#set({ chosen });

  copy = () => {
    const { chosen, page } = this.#state;
    if (page && chosen.length > 0) this.#set({ copied: { layer: page.layer, parts: chosen } });
  };

  /** One that's copied goes on all that are picked, and a few go on as many, one by one. */
  paste = () => {
    const { chosen, copied, page } = this.#state;
    if (!page || !copied || chosen.length === 0) return;
    const { layer, parts } = copied;
    if (parts.length > 1 && parts.length !== chosen.length) {
      return this.tell(`${parts.length} keys copied. Select 1 to copy, or ${parts.length} to paste on.`);
    }
    const pairs = chosen.map((to, i) => [parts.length > 1 ? parts[i]! : parts[0]!, to]);
    this.edit({ do: 'paste', from: layer, to: page.layer, parts: pairs });
  };

  resetChosen = () => {
    const { chosen, page } = this.#state;
    if (page && chosen.length > 0) this.edit({ do: 'each', parts: chosen, edit: { do: 'reset', at: { layer: page.layer, part: chosen[0]! } } });
  };

  /** What's done in the editor to one of the keys that are picked together is done to all of them. */
  #forAll(edit: Edit): Edit {
    const { open, chosen, page } = this.#state;
    const at = edit.at as At | undefined;
    const isOne = !!open && open !== 'layer' && 'part' in open && at?.part === open.part && at.layer === page?.layer;
    if (!isOne || chosen.length < 2 || !chosen.includes(at!.part!) || !['set', 'reset'].includes(edit.do)) return edit;
    return { do: 'each', at: edit.at!, parts: chosen, edit };
  }

  /** `stroke` names what the user is in the middle of, so all of it is one step for Undo. */
  edit = (edit: Edit, stroke: string | null = null) => {
    const last = this.#jobs.at(-1);
    // only the last of a slider's is worth asking for
    const { board } = this.#state;
    const wanted = this.#forAll(edit);
    if (last && 'edit' in last && stroke && last.stroke === stroke && last.board?.id === board?.id) last.edit = wanted;
    else this.#jobs.push({ board, edit: wanted, stroke });
    void this.#run();
  };

  /** Does an edit, and says why it can't be done, or null once it is. */
  tryEdit = (edit: Edit) =>
    new Promise<string | null>((done) => {
      this.#jobs.push({ board: this.#state.board, edit, stroke: null, done });
      void this.#run();
    });

  /** Ends the step that Undo takes back at once. */
  endStroke = () => this.#then(() => (this.#stroke = null));

  /** Does something once the edits before it are in, to the keyboard that's on show now. */
  #then(act: (id: string) => void) {
    const id = this.#state.board?.id ?? '';
    this.#jobs.push({ act: () => act(id) });
    void this.#run();
  }

  undo = () => !this.#state.making && this.#then((id) => this.#step(id, 'undo', 'redo'));
  redo = () => !this.#state.making && this.#then((id) => this.#step(id, 'redo', 'undo'));

  /** It shows what the step was made on, or nobody would see what it did. */
  #step(id: string, from: 'undo' | 'redo', to: 'undo' | 'redo') {
    const desk = this.#desk(id);
    const step = desk[from].pop();
    if (!step) return;
    desk[to].push(step);
    const where = from === 'undo' ? step.from : step.to;
    // one that was made in the list of changes, over some other page, has nothing there to look at
    if (EDITED.includes(where.tab) && id === this.#state.board?.id) {
      // the page of devices can have been left at another keyboard's
      const isOthers = where.device !== id && keyboardsOf(this.#state.status?.boards ?? []).some((one) => one.id === where.device);
      const there = isOthers ? { ...where, device: id } : where;
      // what's open stays open, if it's all in the same place
      if (JSON.stringify({ ...this.#where(), ...there }) !== JSON.stringify(this.#where())) this.#go(there);
    }
    this.#use(id, from === 'undo' ? step.before : step.after);
  }

  discard = () =>
    !this.#state.making && this.#then((id) => {
      const desk = this.#desk(id);
      if (desk.now.changes.length === 0) return;
      const none = { changes: [], saved: [] };
      this.#keepStep(desk, none, this.#where());
      this.#use(id, none);
    });

  #use(id: string, edits: Edits) {
    this.#desk(id).now = edits;
    this.#stroke = null;
    this.#isStale = true;
    this.#showSteps(id);
  }

  #keepStep(desk: Desk, after: Edits, to: Where) {
    desk.undo.push({ before: desk.now, after, from: this.#where(), to });
    if (desk.undo.length > MOST_STEPS) desk.undo.shift();
    desk.redo = [];
  }

  /**
   * A new layer for an app, or the one that it has already. It starts empty, or as the layer `like` is. An app's name may
   * be another layer's.
   */
  add = (name: string, match: Match, like?: string) => {
    const layers = this.#state.page?.layers ?? [];
    const there = layers.find(({ matches }) => matches?.some((one) => JSON.stringify(one) === JSON.stringify(match)));
    if (there) {
      this.show(there.name);
      if (like) this.tell(`${name} has a layer already. This is it.`, false);
      return;
    }
    let free = name;
    for (let i = 2; layers.some((layer) => layer.name === free); i++) free = `${name} ${i}`;
    this.edit({ do: 'add', at: { layer: free }, when: { match: [match] }, ...(like && { like }) });
  };

  // ---- a keycode's menu

  #begin(making: Pick<Making, 'host' | 'name' | 'isNew' | 'isNamed'>) {
    this.dropKeycode();
    this.#set({ making: { ...making, why: null }, wrong: null });
    this.#then((id) => {
      this.#stroke = null;
      this.#before = { id, edits: this.#desk(id).now };
      this.#showSteps(id);
    });
  }

  /** One that's made: for a key's `host`, or by itself. */
  openKeycode = (name: string, host: string | null = null) => {
    if (!host && this.#state.tab !== 'keyboard') this.openTab('keyboard');
    this.#begin({ host, name, isNew: false, isNamed: true });
    this.#refresh();
  };

  /** One for a key. The core gives it a name, from what the user has searched for if there's something. */
  newKeycode = async (host: string, typed: string) => {
    if (!this.#state.page) return;
    this.#begin({ host, name: null, isNew: true, isNamed: !!typed.trim() });
    const why = await this.tryEdit({ do: 'new', typed });
    if (why === null) return;
    this.dropKeycode();
    this.tell(why);
  };

  /** Without a name, a new one is called after what it does. */
  nameKeycode = async (text: string) => {
    const { making } = this.#state;
    if (!making?.name) return;
    const isNamed = !making.isNew || !!text.trim();
    this.#set({ making: { ...making, isNamed, why: null } });
    const why = text.trim() ? await this.tryEdit({ do: 'rename', at: { keycode: making.name }, to: text }) : null;
    if (why && this.#state.making) this.#set({ making: { ...this.#state.making, why } });
  };

  /** Closes the menu, with everything as it was before. */
  dropKeycode = () => {
    if (!this.#state.making || this.#isEnding) return;
    this.#set({ making: null, wrong: null });
    this.#then(() => this.#end(false));
  };

  /** Closes it with what was done. `give` hears the keycode's name, to put it on the key. */
  keepKeycode = async (give?: (name: string) => void) => {
    if (!this.#state.making || this.#isEnding) return;
    this.#isEnding = true;
    await new Promise<void>((done) => this.#then(() => done()));
    const { making, page } = this.#state;
    const made = page?.keycode;
    let why = making!.why ?? (made ? null : 'There’s no such keycode any more.');
    if (made && !why && !making!.isNamed && made.suggested !== made.name) {
      why = await this.tryEdit({ do: 'rename', at: { keycode: made.name }, to: made.suggested });
    }
    if (why) {
      this.#isEnding = false;
      this.#set({ making: { ...making!, why } });
      return;
    }
    give?.(this.#state.making!.name!);
    this.#then(() => this.#close());
  };

  /** Takes it away, also from its keys. */
  deleteKeycode = async () => {
    const edit = this.#state.page?.keycode?.editor.remove?.edit;
    if (!edit || !this.#state.making || this.#isEnding) return;
    this.#isEnding = true;
    const why = await this.tryEdit(edit);
    if (why) this.tell(why);
    this.#then(() => this.#close());
  };

  #close() {
    this.#isEnding = false;
    this.#set({ making: null, wrong: null });
    this.#end(true);
  }

  /** All of it is one step for Undo, or it never was. */
  #end(isKept: boolean) {
    const before = this.#before;
    this.#before = null;
    if (!before) return;
    const desk = this.#desk(before.id);
    const after = desk.now;
    desk.now = before.edits;
    const isOther = JSON.stringify(after.changes) !== JSON.stringify(before.edits.changes);
    if (isKept && isOther) this.#keepStep(desk, after, this.#where());
    this.#use(before.id, isKept ? after : before.edits);
  }

  /** Puts the edits on the keyboard. More can be made meanwhile. */
  save = () => !this.#state.making && this.#then((id) => void this.#save(id));

  async #save(board: string) {
    const desk = this.#desk(board);
    const saved = desk.now.changes;
    if (!board || this.#state.isSaving || saved.length === 0) return;
    this.#saving = board;
    this.#set({ isSaving: true, progress: 0, notice: null });
    let trouble: string | null = null;
    try {
      await this.#shell.ask({ do: 'save', board, changes: saved });
    } catch (why) {
      trouble = (why as Error).message;
    }
    this.#then(() => {
      if (trouble === null) {
        // every list is from before the save now, those for Undo too
        const all = [...desk.undo, ...desk.redo].flatMap(({ before, after }) => [before, after]);
        const before = this.#before?.id === board ? [this.#before.edits] : [];
        for (const edits of new Set([desk.now, ...before, ...all])) edits.saved = [...edits.saved, ...saved];
        this.#stroke = null;
      }
      this.#isStale = true;
      this.#saving = null;
      // another one can be on show by now
      const its = this.#state.board?.id === board ? undefined : boardsOf(this.#state).find(({ id }) => id === board);
      const what = its ? `${titleOf(its, this.#state)} isn’t saved` : 'Save failed';
      this.#set({ isSaving: false, notice: trouble === null ? null : { text: `${what}: ${trouble}`, isBad: true } });
      this.#showSteps(board);
    });
  }

  tell = (text: string, isBad = true) => this.#set({ notice: { text: alone(text), isBad } });
  dismiss = () => this.#set({ notice: null });
  setThemes = (themes: Themes) => this.#set({ themes });

  setDraft = (draft: Palette | null) => this.#set({ draft });

  // ---- asking

  #refresh() {
    this.#isStale = true;
    void this.#run();
  }

  /** One after another: an edit is made to the list that the one before it left. */
  async #run() {
    if (this.#isBusy) return;
    this.#isBusy = true;
    while (this.#jobs.length > 0 || this.#isStale) {
      const next = this.#jobs.shift();
      if (next && 'act' in next) {
        next.act();
        continue;
      }
      this.#isStale = false;
      await this.#look(next ?? null);
    }
    this.#isBusy = false;
  }

  async #look(wanted: Wanted | null) {
    const { service } = this.#state;
    const board = wanted ? wanted.board : this.#state.board;
    const open = this.#opened();
    if (!board?.id || service !== 'here') {
      const why = 'Can’t make changes: host service not running.';
      if (wanted?.done) wanted.done(why);
      else if (wanted) this.tell(why);
      return;
    }
    const where = this.#where();
    const desk = this.#desk(board.id);
    const { changes, saved } = desk.now;
    const isSaving = this.#saving === board.id;
    const { edit, stroke = null } = wanted ?? {};
    // a layer or a keycode that gets a name is the one to show from then on
    const { making } = this.#state;
    const at = edit?.at as At | undefined;
    const name = edit?.do === 'add' ? at!.layer : edit?.do === 'rename' ? String(edit.to) : null;
    const layer = name && at!.layer ? name : where.layer;
    const keycode = name && at!.keycode === making?.name ? name : (making?.name ?? null);
    try {
      const page = await this.#shell.ask<Look>({
        do: 'look', board: board.id, layer, open, ...(keycode && { keycode }), changes, saved, isSaving,
        ...(edit && { edit }),
      });
      const there = { ...where, layer: page.layer };
      const now = { changes: page.changes, saved: [] };
      // the menu's are one step, once it's done
      const isMaking = this.#before?.id === board.id;
      if (edit && !isMaking && JSON.stringify(page.changes) !== JSON.stringify(changes)) {
        const last = desk.undo.at(-1);
        if (last && stroke !== null && stroke === this.#stroke) Object.assign(last, { after: now, to: there });
        else this.#keepStep(desk, now, there);
        this.#stroke = stroke;
      }
      desk.now = now;
      const isSame = JSON.stringify(this.#where()) === JSON.stringify(where) && this.#state.making?.name === making?.name;
      if (this.#state.board?.id !== board.id || !isSame || this.#opened() !== open) {
        // the user has gone on to something else
        this.#isStale = true;
      } else {
        if (page.leftOut) this.tell(`Not copied. ${page.leftOut.join(' · ')}`, false);
        this.#set({ page: share(this.#state.page, page), trouble: null, ...there, ...(edit && { wrong: null }) });
      }
      if (making && this.#state.making && isMaking && (keycode || edit?.do === 'new')) {
        if (page.keycode) this.#set({ making: { ...this.#state.making, name: page.keycode.name } });
        // it's gone, maybe from another computer
        else if (!this.#isEnding) this.dropKeycode();
      }
      this.#showSteps(board.id);
      wanted?.done?.(null);
      if (open || making) void this.#askAbout();
    } catch (why) {
      const text = why instanceof Failed ? why.message : String(why);
      const isOnShow = this.#state.board?.id === board.id;
      if (!edit) return isOnShow ? this.#set({ trouble: text }) : void (this.#isStale = true);
      if (wanted?.done) return wanted.done(text);
      // next to what it was for, if that's on show
      const at = JSON.stringify(edit.at);
      const { page } = this.#state;
      const sections = [page?.editor, page?.keycode?.editor].flatMap((editor) => editor?.sections ?? []);
      const fields = sections.flatMap(({ tabs }) => tabs).flatMap((tab) => tab.fields);
      if (isOnShow && fields.some((field) => JSON.stringify(field.at) === at)) this.#set({ wrong: { at, why: text } });
      else this.tell(text);
    }
  }

  async #askAbout() {
    const board = this.#state.board?.id;
    if (!board || this.#isAskingAbout || (this.#about?.board === board && !this.#about.isStale)) return;
    this.#isAskingAbout = true;
    const asked = (this.#about = { board, isStale: false });
    try {
      const { changes, saved } = this.#desk(board).now;
      const about = await this.#shell.ask<About>({ do: 'about', board, changes, saved });
      if (this.#about === asked) this.#set({ about });
    } catch {
      if (this.#about === asked) this.#about = null;
    }
    this.#isAskingAbout = false;
    // another keyboard has come on show meanwhile, and nobody has asked about that one
    if (this.#state.board?.id !== board && (this.#opened() || this.#state.making)) void this.#askAbout();
  }

  // ---- what's set for this computer

  settings = (): AppSettings => this.#state.status?.settings.app ?? {};

  set = (some: Partial<AppSettings>) => this.change({ app: { ...this.settings(), ...some } });

  /** Looks for a newer app. The user is told of a failure only if they've asked for it. */
  lookForUpdate = async (isAsked = true) => {
    const { newer, look } = this.#state.update;
    if (look === 'looking') return;
    this.#lookedAt = Date.now();
    this.#set({ update: { newer, look: 'looking' } });
    try {
      this.#set({ update: { newer: await this.#shell.lookForUpdate(), look: 'done' } });
    } catch (why) {
      this.#set({ update: { newer, look: isAsked ? { why: String(why) } : 'none yet' } });
    }
  };

  #lookDaily() {
    const looks = this.#state.status && this.settings().looksForUpdates !== false;
    if (looks && Date.now() - this.#lookedAt >= DAY) void this.lookForUpdate(false);
  }

  /** The service's, for this computer. */
  change = (change: Partial<Status['settings']>) => {
    const { status } = this.#state;
    if (!status) return;
    const { settings } = status;
    const use = (now: Status['settings']) => this.#set({ status: { ...this.#state.status!, settings: now } });
    use({ ...settings, ...change });
    this.#shell.ask({ do: 'settings', change }).catch((why: Error) => {
      use(settings);
      this.tell(why.message);
    });
  };
}
