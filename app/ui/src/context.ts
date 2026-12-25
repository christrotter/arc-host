import { createContext, useContext, useEffect, useState, useSyncExternalStore } from 'react';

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

/** What the service answers, and again each time that `when` is another one. Null until then, or if it can't. */
export function useAnswer<T>(request: { do: string } & Record<string, unknown>, when: unknown): T | null {
  const { shell } = useHere();
  const [answer, setAnswer] = useState<T | null>(null);
  const asked = JSON.stringify(request);
  useEffect(() => {
    let isOver = false;
    const use = (it: T | null) => void (isOver || setAnswer(it));
    shell.ask<T>(JSON.parse(asked) as typeof request).then(use, () => use(null));
    return () => {
      isOver = true;
    };
  }, [shell, asked, when]);
  return answer;
}
