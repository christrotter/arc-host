// What the page knows, and what it does with the user's edits. The core makes the page for a list of changes: this keeps
// that list, with the ones before it for Undo, and asks for one page after another.

import { share } from './share.ts';
import { Failed, type Heard, type Shell } from './shell.ts';
import type { About, AppSettings, Board, Change, Edit, Look, Match, Open, Status } from './types.ts';

/** Unsaved changes, and what has been saved since the list was made. */
interface Edits {
  changes: Change[];
  saved: Change[];
}

/** What Undo takes back and Redo does again, and the layer that was on show before and after it. */
interface Step {
  before: Edits;
  after: Edits;
  from: string;
  to: string;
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
  board: Board | null;
  layer: string;
  open: Open | null;
  page: Look | null;
  /** why there's no page, or no newer one */
  trouble: string | null;
  /** what the last edit did wrong, by the place that it was for */
  wrong: { at: string; why: string } | null;
  about: About | null;
  canUndo: boolean;
  canRedo: boolean;
  isSaving: boolean;
  /** how much of it is on the keyboard, 0 to 1 */
  progress: number;
  /** something to tell the user until they've seen it */
  notice: { text: string; isBad: boolean } | null;
}

/**
 * What's waiting its turn: an edit, or something else that's done to the lists. Edits with the same stroke are one step
 * for Undo: a slider's, or a word's that's typed.
 */
type Job = { edit: Edit; stroke: string | null } | { act: () => void };

const MOST_STEPS = 200;

export class Store {
  #state: State = {
    service: 'unknown', status: null, board: null, layer: '', open: null, page: null, trouble: null, wrong: null,
    about: null, canUndo: false, canRedo: false, isSaving: false, progress: 0, notice: null,
  };
  #listeners = new Set<() => void>();
  #desks = new Map<string, Desk>();
  #shell: Shell;
  #keep: Pick<Storage, 'getItem' | 'setItem' | 'removeItem'> | null;
  #jobs: Job[] = [];
  /** what the last edit was part of */
  #stroke: string | null = null;
  #isStale = false;
  #isBusy = false;
  /** the board that `about` is for, and whether it could have changed */
  #about: { board: string; isStale: boolean } | null = null;
  #isAskingAbout = false;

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
        const { boards, away, picked } = heard as unknown as Status;
        this.#useStatus({ ...status, boards, away, picked });
        return;
      }
      case 'front':
      case 'settings':
        this.#set({ status: { ...status, [heard.event]: heard[heard.event] } });
        return;
      case 'setup':
        if (this.#about) this.#about.isStale = true;
        // a save's own comes just before its answer, which says more
        if (heard.board === this.#state.board?.id && !this.#state.isSaving) this.#refresh();
        return;
      case 'moved':
        if (heard.board === this.#state.board?.id) this.#set({ progress: Number(heard.done) / Number(heard.of) });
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
    const keyboards = status.boards.filter((board) => board.product === 'keyboard' && board.id);
    const board = keyboards.find((one) => one.isActive) ?? keyboards.find((one) => one.id === before?.id) ?? keyboards[0] ?? null;
    // one that's unplugged stays on show
    if (!board) {
      this.#set({ status, trouble: this.#state.page ? null : this.#state.trouble });
      return;
    }
    const isOther = board.id !== before?.id;
    this.#set({ status, board, ...(isOther && { page: null, open: null, about: null }) });
    if (isOther) this.#showSteps();
    // it's read by now, or another one, or the pedals have come, which know other keycodes
    if (isOther || (board.stage === 'ready' && before?.stage !== 'ready') || !this.#state.page) this.#refresh();
    if (this.#about) this.#about.isStale = true;
  }

  /** Whether a keyboard is there that can be saved to. */
  isThere = () => {
    const { service, status, board } = this.#state;
    return service === 'here' && !!status?.boards.some((one) => one.id === board?.id && one.stage === 'ready');
  };

  #desk(): Desk {
    const id = this.#state.board?.id ?? '';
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

  #showSteps() {
    const { now, undo, redo } = this.#desk();
    this.#set({ canUndo: undo.length > 0, canRedo: redo.length > 0 });
    const name = `edits ${this.#state.board?.id}`;
    if (now.changes.length > 0) this.#keep?.setItem(name, JSON.stringify(now));
    else this.#keep?.removeItem(name);
  }

  // ---- what's on show

  show = (layer: string) => {
    if (layer === this.#state.layer && !this.#state.open) return;
    this.#set({ layer, open: null, wrong: null });
    this.#refresh();
  };

  openEditor = (open: Open | null) => {
    this.#stroke = null;
    this.#set({ open, wrong: null, ...(open === null && this.#state.page && { page: { ...this.#state.page, editor: null } }) });
    if (open) this.#refresh();
  };

  /** The layer of the app that was in front, for a window that's just been opened. */
  #showFront() {
    const layer = this.#state.board && this.#state.status?.boards.find((one) => one.id === this.#state.board?.id)?.appLayer;
    if (layer && !this.#state.open) this.show(layer);
  }

  // ---- edits

  /** `stroke` names what the user is in the middle of, so all of it is one step for Undo. */
  edit = (edit: Edit, stroke: string | null = null) => {
    const last = this.#jobs.at(-1);
    // only the last of a slider's is worth asking for
    if (last && 'edit' in last && stroke && last.stroke === stroke) last.edit = edit;
    else this.#jobs.push({ edit, stroke });
    void this.#run();
  };

  /** Ends the step that Undo takes back at once. */
  endStroke = () => this.#then(() => (this.#stroke = null));

  /** Does something once the edits before it are in. */
  #then(act: () => void) {
    this.#jobs.push({ act });
    void this.#run();
  }

  undo = () => this.#then(() => this.#step('undo', 'redo'));
  redo = () => this.#then(() => this.#step('redo', 'undo'));

  /** It shows the layer that the step was on, or nobody would see what it did. */
  #step(from: 'undo' | 'redo', to: 'undo' | 'redo') {
    const desk = this.#desk();
    const step = desk[from].pop();
    if (!step) return;
    desk[to].push(step);
    const layer = from === 'undo' ? step.from : step.to;
    if (layer !== this.#state.layer) this.#set({ layer, open: null, wrong: null });
    this.#use(desk, from === 'undo' ? step.before : step.after);
  }

  discard = () =>
    this.#then(() => {
      const desk = this.#desk();
      if (desk.now.changes.length === 0) return;
      const none = { changes: [], saved: [] };
      this.#keepStep(desk, none, this.#state.layer);
      this.#use(desk, none);
    });

  #use(desk: Desk, edits: Edits) {
    desk.now = edits;
    this.#stroke = null;
    this.#isStale = true;
    this.#showSteps();
  }

  #keepStep(desk: Desk, after: Edits, to: string) {
    desk.undo.push({ before: desk.now, after, from: this.#state.layer, to });
    if (desk.undo.length > MOST_STEPS) desk.undo.shift();
    desk.redo = [];
  }

  /** A new app layer. An app's name may be another layer's already. */
  add = (name: string, match: Match[]) => {
    const taken = new Set(this.#state.page?.layers.map((layer) => layer.name));
    let free = name;
    for (let i = 2; taken.has(free); i++) free = `${name} ${i}`;
    this.edit({ do: 'add', name: free, when: { match } });
  };

  /** Puts the edits on the keyboard. More can be made meanwhile. */
  save = () => this.#then(() => void this.#save());

  async #save() {
    const board = this.#state.board?.id;
    const desk = this.#desk();
    const saved = desk.now.changes;
    if (!board || this.#state.isSaving || saved.length === 0) return;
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
        for (const edits of new Set([desk.now, ...all])) edits.saved = [...edits.saved, ...saved];
        this.#stroke = null;
      }
      this.#isStale = true;
      this.#set({ isSaving: false, notice: trouble === null ? null : { text: `Not saved: ${trouble}`, isBad: true } });
    });
  }

  tell = (text: string) => this.#set({ notice: { text, isBad: true } });
  dismiss = () => this.#set({ notice: null });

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

  async #look(wanted: { edit: Edit; stroke: string | null } | null) {
    const { board, layer, open, service, isSaving } = this.#state;
    if (!board?.id || service !== 'here') {
      if (wanted) this.tell('Nothing can be changed while the service isn’t running.');
      return;
    }
    const desk = this.#desk();
    const { changes, saved } = desk.now;
    const { edit, stroke = null } = wanted ?? {};
    // a layer that gets a name is the one to show from then on
    const next = edit?.do === 'add' ? edit.name : edit?.do === 'rename' ? edit.to : layer;
    try {
      const page = await this.#shell.ask<Look>({ do: 'look', board: board.id, layer: next, open, changes, saved, isSaving, ...(edit && { edit }) });
      const now = { changes: page.changes, saved: [] };
      if (edit && JSON.stringify(page.changes) !== JSON.stringify(changes)) {
        const last = desk.undo.at(-1);
        if (last && stroke !== null && stroke === this.#stroke) Object.assign(last, { after: now, to: page.layer });
        else this.#keepStep(desk, now, page.layer);
        this.#stroke = stroke;
      }
      desk.now = now;
      if (this.#state.board?.id !== board.id || this.#state.layer !== layer || this.#state.open !== open) {
        // the user has gone on to something else
        this.#isStale = true;
      } else {
        const shared = share(this.#state.page, page);
        this.#set({ page: shared, trouble: null, layer: page.layer, ...(edit && { wrong: null }) });
      }
      this.#showSteps();
      if (open) void this.#askAbout();
    } catch (why) {
      const text = why instanceof Failed ? why.message : String(why);
      if (!edit) return this.#set({ trouble: text });
      // next to what it was for, if that's on show
      const at = JSON.stringify(edit.do === 'rename' ? { layer: edit.name } : edit.at);
      const fields = this.#state.page?.editor?.sections.flatMap(({ tabs }) => tabs).flatMap((tab) => tab.fields);
      if (fields?.some((field) => JSON.stringify(field.at) === at)) this.#set({ wrong: { at, why: text } });
      else this.tell(text);
    }
  }

  async #askAbout() {
    const board = this.#state.board?.id;
    if (!board || this.#isAskingAbout || (this.#about?.board === board && !this.#about.isStale)) return;
    this.#isAskingAbout = true;
    this.#about = { board, isStale: false };
    try {
      const { changes, saved } = this.#desk().now;
      this.#set({ about: await this.#shell.ask<About>({ do: 'about', board, changes, saved }) });
    } catch {
      this.#about = null;
    }
    this.#isAskingAbout = false;
  }

  // ---- the app's own settings

  settings = (): AppSettings => this.#state.status?.settings.app ?? {};

  set = (some: Partial<AppSettings>) => {
    const { status } = this.#state;
    if (!status) return;
    const app = { ...status.settings.app, ...some };
    this.#set({ status: { ...status, settings: { ...status.settings, app } } });
    this.#shell.ask({ do: 'settings', change: { app } }).catch((why: Error) => {
      this.#set({ notice: { text: why.message, isBad: true } });
    });
  };
}
