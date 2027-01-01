// A log as it is now, and what's added to it. Its older files are read as they're needed.

import { useCallback, useEffect, useRef, useState } from 'react';

import { useHere } from '../context.ts';
import { type Kind, type Line, filesOf, read } from './read.ts';

/** Between two looks at the files, in ms. */
const AGAIN = 1000;
/** So many older files are read by themselves. Each has 5 MB. */
const MOST = 5;

/** Does something now and then, for as long as somebody can see it. The next time starts once this one's over. */
function useAgain(run: () => Promise<void>) {
  useEffect(() => {
    let next: ReturnType<typeof setTimeout> | undefined;
    let [isBusy, isOver] = [false, false];
    const go = async () => {
      clearTimeout(next);
      if (isBusy || isOver || document.hidden) return;
      isBusy = true;
      await run().catch(() => {});
      isBusy = false;
      if (!isOver) next = setTimeout(go, AGAIN);
    };
    void go();
    document.addEventListener('visibilitychange', go);
    return () => {
      isOver = true;
      clearTimeout(next);
      document.removeEventListener('visibilitychange', go);
    };
  }, [run]);
}

export interface LogNow {
  /** the first first. Null until they're read */
  lines: Line[] | null;
  hasOlder: boolean;
  /** Reads another file. By itself (`isAsked` is false) only a few are. */
  readOlder(isAsked: boolean): void;
  /** the next one is only read when the user asks for it */
  isMany: boolean;
}

export function useLog(kind: Kind): LogNow {
  const { shell, store } = useHere();
  const [lines, setLines] = useState<Line[] | null>(null);
  const [files, setFiles] = useState<string[]>([]);
  const [older, setOlder] = useState(0);
  /** how far the newest file is read, which reading it is, as it starts over at times, and whether an older one is on its way */
  const now = useRef({ to: 0, turn: 0, isReading: false });
  const nameOf = useCallback((board: string) => {
    const found = store.get().status?.boards.find(({ id, serial }) => id === board || serial === board);
    return found?.product ?? board.slice(0, 8);
  }, [store]);
  useEffect(() => () => {
    now.current = { to: 0, turn: now.current.turn + 1, isReading: false };
    setLines(null);
    setOlder(0);
  }, [kind]);
  useAgain(useCallback(async () => {
    const { turn, to } = now.current;
    const found = filesOf(kind, (await shell.logs()).map(({ name }) => name));
    const part = found[0] ? await shell.log(found[0], to) : { text: '', from: 0, to: 0 };
    // it's another log by now
    if (turn !== now.current.turn) return;
    setFiles((before) => (before.join() === found.join() ? before : found));
    // it's full and there's a new one, or they were deleted
    const isNew = part.from < to || to === 0;
    now.current.to = part.to;
    if (isNew) {
      now.current = { to: part.to, turn: turn + 1, isReading: false };
      setOlder(0);
      // an empty one is the same again each time
      setLines((before) => (before?.length === 0 && !part.text ? before : read(part.text, nameOf)));
    } else if (part.text) setLines((before) => [...(before ?? []), ...read(part.text, nameOf)]);
  }, [shell, kind, nameOf]));
  const next = files[older + 1];
  const isMany = older >= MOST;
  const readOlder = useCallback((isAsked: boolean) => {
    const { turn, isReading } = now.current;
    if (!next || isReading || (isMany && !isAsked)) return;
    now.current.isReading = true;
    const done = (text: string) => {
      if (turn !== now.current.turn) return;
      now.current.isReading = false;
      setLines((before) => [...read(text, nameOf), ...(before ?? [])]);
      setOlder((before) => before + 1);
    };
    shell.log(next, 0).then(({ text }) => done(text), () => done(''));
  }, [shell, next, isMany, nameOf]);
  return { lines, hasOlder: lines !== null && !!next, readOlder, isMany };
}
