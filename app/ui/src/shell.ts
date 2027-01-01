// The page's way to the window that it's in, and through that to the service and the computer.

import type { Folder, Names } from './theme/format.ts';
import type { App } from './types.ts';

interface Tauri {
  core: { invoke(command: string, more?: Record<string, unknown>): Promise<unknown> };
  event: { listen(event: string, heard: (event: { payload: unknown }) => void): Promise<unknown> };
}

/** Why the service couldn't do something. */
export class Failed extends Error {
  answer: Record<string, unknown>;

  constructor(answer: unknown) {
    const all = typeof answer === 'object' && answer !== null ? (answer as Record<string, unknown>) : { error: answer };
    super(String(all.error));
    this.answer = all;
  }
}

/** `not at login` if it only runs when the user starts it, `needs user` if they've turned it off in the computer's settings, `not found` if this app has no service in it. */
export type Login = 'on' | 'not at login' | 'off' | 'needs user' | 'not found';

export interface Log {
  name: string;
  size: number;
  /** when something was last written to it, in seconds since 1970 */
  changed: number;
}

/** The user's own themes and palettes. Another `stamp` means that something in them has changed. */
export interface OwnThemes {
  stamp: string;
  themes: Folder[];
  /** the text of each palette's file, by its name without `.json` */
  palettes: Names;
}

/** A newer app. */
export interface Newer {
  version: string;
  /** what's new in it, as Markdown with no more than a list */
  notes: string;
}

/** Something that the service said by itself, or the window. */
export type Heard = { event: string } & Record<string, unknown>;

export interface Shell {
  /** Asks the service. */
  ask<T>(request: { do: string } & Record<string, unknown>): Promise<T>;
  /**
   * Tells what the service says from now on. The first is `here` with how things are, and again each time that the
   * service is back after a `gone`. The window's own are `opened`, `hour`, each time that one has gone by, and
   * `showUpdate`.
   */
  listen(heard: (heard: Heard) => void): Promise<void>;
  /** The apps that run and have windows. */
  apps(): Promise<App[]>;
  /** An app that's on this computer, by its bundle id or its name. */
  app(of: { bundleId?: string; name?: string }): Promise<App | null>;
  /** Lets the user click on an app's window. Null if they don't. */
  point(): Promise<App | null>;
  /** Lets the user pick a folder. Null if they don't. `what` says what it's for. */
  folder(what: string): Promise<string | null>;
  /** Lets the user pick a file with firmware, which is there to be installed from then on. Null if they don't. */
  openFirmware(): Promise<{ id: string } | null>;
  /** Writes a build to a file for another computer, in a folder that the user picks. It gives where. Null if they don't. */
  saveFirmware(id: string): Promise<string | null>;
  /** Shows where a file or a folder is on the computer. */
  reveal(path: string): Promise<void>;
  /** When this app was built, and from what. Null if it isn't an installed one. */
  build(): Promise<string | null>;
  /** Looks for a newer app in the releases. Null if there's none. */
  lookForUpdate(): Promise<Newer | null>;
  /** Installs the one that was found. The app ends then and the new one opens. */
  getUpdate(): Promise<void>;
  /** Lets the user pick a newer app. The app ends then and the new one opens. False if they don't. */
  update(): Promise<boolean>;
  /** Whether the service is started at login. */
  login(): Promise<Login>;
  /** Starts the service, if it doesn't run. The first time, it's also started at login from then on. */
  start(): Promise<void>;
  /** Stops it until it's started again, or until the next login. */
  stop(): Promise<void>;
  restart(): Promise<void>;
  /** Whether it's started at the next login. It goes on as it is. */
  atLogin(isOn: boolean): Promise<void>;
  /** Shows where in the computer's settings the user allows something. */
  privacy(what: 'site' | 'control'): Promise<void>;
  /** The service's logs. */
  logs(): Promise<Log[]>;
  /** What has been written to one since then. If it has started again meanwhile, that's from 0. */
  log(name: string, from: number): Promise<{ text: string; from: number; to: number }>;
  /** The user's own themes and palettes. Null if they're still what they were at the stamp that was `seen`. */
  themes(seen: string): Promise<OwnThemes | null>;
  /** Writes a palette of the user's own, in place of one with the same `id`. */
  savePalette(id: string, text: string): Promise<void>;
  deletePalette(id: string): Promise<void>;
  /** Shows an address in the browser. */
  browse(address: string): Promise<void>;
  /** Puts something in the service's log that only the page knows. */
  note(text: string): Promise<void>;
  /** There's something in the window now, so it can be shown. */
  ready(): Promise<void>;
  /** Says in the menu bar how the keyboard is: in words, and with an icon for `ready`, `trouble` or neither. */
  state(words: string, kind: string): Promise<void>;
}

export function tauriShell(): Shell {
  const { core, event } = (window as unknown as { __TAURI__: Tauri }).__TAURI__;
  const call = async <T>(command: string, more?: Record<string, unknown>) => (await core.invoke(command, more)) as T;
  const failed = (why: unknown): never => {
    throw new Failed(why);
  };
  return {
    ask: (request) => call<never>('ask', { request }).catch(failed),
    async listen(heard) {
      await event.listen('heard', ({ payload }) => heard(payload as Heard));
      await call('listen');
    },
    apps: () => call('apps'),
    app: (of) => call('app', of),
    point: () => call('point'),
    folder: (what) => call('folder', { what }),
    openFirmware: () => call<{ id: string } | null>('open_firmware').catch(failed),
    saveFirmware: (firmware) => call<string | null>('save_firmware', { firmware }).catch(failed),
    reveal: (path) => call('reveal', { path }),
    build: () => call('build'),
    update: () => call('update'),
    lookForUpdate: () => call('look_for_update'),
    getUpdate: () => call('get_update'),
    login: () => call('login'),
    start: () => call('start'),
    stop: () => call('stop'),
    restart: () => call('restart'),
    atLogin: (isOn) => call('at_login', { on: isOn }),
    privacy: (what) => call('privacy', { what }),
    logs: () => call('logs'),
    log: (name, from) => call('log', { name, from }),
    themes: (seen) => call('themes', { seen }),
    savePalette: (id, text) => call('save_palette', { id, text }),
    deletePalette: (id) => call('delete_palette', { id }),
    browse: (address) => call('browse', { address }),
    note: (text) => call('note', { text }),
    ready: () => call('ready'),
    state: (words, kind) => call('state', { words, kind }),
  };
}
