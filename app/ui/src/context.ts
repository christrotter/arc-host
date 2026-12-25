import { createContext, useContext, useSyncExternalStore } from 'react';

import type { Shell } from './shell.ts';
import type { State, Store } from './store.ts';

/** What every part of the window can get at. */
export const Here = createContext<{ store: Store; shell: Shell } | null>(null);

export function useHere() {
  const here = useContext(Here);
  if (!here) throw new Error('this is only drawn in the window');
  return here;
}

export function useStore(): State {
  const { store } = useHere();
  return useSyncExternalStore(store.subscribe, store.get);
}
