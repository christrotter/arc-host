// Names and pictures of the apps that layers are for. The window looks them up on this computer.

import { useEffect, useSyncExternalStore } from 'react';

import { useHere } from '../context.ts';
import type { Shell } from '../shell.ts';
import type { App, Match } from '../types.ts';

const known = new Map<string, App | null>();
const listeners = new Set<() => void>();
let version = 0;

function look(shell: Shell, of: Match) {
  const key = JSON.stringify(of);
  if (known.has(key)) return;
  known.set(key, null);
  void shell.app(of).then((app) => {
    known.set(key, app);
    version++;
    listeners.forEach((listener) => listener());
  }, () => {});
}

const queryOf = ({ bundleId, exe, name }: Match): Match | null => (bundleId ? { bundleId } : exe ? { exe } : name ? { name } : null);

/** What a layer for an app has of it: what its OS knows it by. */
export const matchOf = ({ bundleId, exe, name }: App): Match => queryOf({ bundleId: bundleId ?? undefined, exe: exe ?? undefined, name })!;

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** The apps that matches are for, once they're known. A site has none. */
function useApps(matches: Match[]): (App | null)[] {
  const { shell } = useHere();
  useSyncExternalStore(subscribe, () => version);
  const all = matches.map(queryOf);
  useEffect(() => {
    for (const of of all) if (of) look(shell, of);
  }, [JSON.stringify(all), shell]);
  return all.map((of) => (of && known.get(JSON.stringify(of))) ?? null);
}

export const useApp = (match: Match) => useApps([match])[0]!;

/** What people call them. */
export function useNames(matches: Match[]): string[] {
  const apps = useApps(matches);
  return matches.map(({ domain, bundleId, exe, name }, i) =>
    domain ?? apps[i]?.name ?? name ?? bundleId ?? exe ?? 'something that this version doesn’t know');
}

/** Puts in what was found some other way. */
export function remember(app: App) {
  known.set(JSON.stringify(matchOf(app)), app);
  version++;
  listeners.forEach((listener) => listener());
}
