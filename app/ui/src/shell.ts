// The page's way to the window that it's in, and through that to the service and the computer.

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

/** Something that the service said by itself, or the window. */
export type Heard = { event: string } & Record<string, unknown>;

export interface Shell {
  /** Asks the service. */
  ask<T>(request: { do: string } & Record<string, unknown>): Promise<T>;
  /**
   * Tells what the service says from now on. The first is `here` with how things are, and again each time that the
   * service is back after a `gone`. The window's own is `opened`.
   */
  listen(heard: (heard: Heard) => void): Promise<void>;
  /** The apps that run and have windows. */
  apps(): Promise<App[]>;
  /** An app that's on this computer, by its bundle id or its name. */
  app(of: { bundleId?: string; name?: string }): Promise<App | null>;
  /** Lets the user click on an app's window. Null if they don't. */
  point(): Promise<App | null>;
  /** Starts the service, if it doesn't run. */
  start(): Promise<void>;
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
  return {
    ask: (request) =>
      call<never>('ask', { request }).catch((why: unknown) => {
        throw new Failed(why);
      }),
    async listen(heard) {
      await event.listen('heard', ({ payload }) => heard(payload as Heard));
      await call('listen');
    },
    apps: () => call('apps'),
    app: (of) => call('app', of),
    point: () => call('point'),
    start: () => call('start'),
    browse: (address) => call('browse', { address }),
    note: (text) => call('note', { text }),
    ready: () => call('ready'),
    state: (words, kind) => call('state', { words, kind }),
  };
}
