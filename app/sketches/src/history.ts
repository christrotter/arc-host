// What's been set in the sketches, with undo, redo and saves as the app would have them.

import { useCallback, useEffect, useMemo, useState } from 'react';

/** By layer, part and setting. What isn't there is as it was made. */
type Kept = Record<string, unknown>;
interface Step {
  kept: Kept;
  layer: string;
  gesture: number;
}
export interface Save {
  at: Date;
  kept: Kept;
}
interface All {
  now: Kept;
  undo: Step[];
  redo: Step[];
  saves: Save[];
}
const MOST_SAVES = 25;
export type Keep = <V>(name: string, first: V) => [V, (value: V | undefined) => void];

/** One press of the mouse or a key, so that a slider's whole drag is one step. */
let gesture = 0;
for (const kind of ['pointerdown', 'keydown'] as const) window.addEventListener(kind, (event) => void ((event as KeyboardEvent).repeat || gesture++), true);

const differing = (a: Kept, b: Kept): string[] => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((key) => JSON.stringify(a[key]) !== JSON.stringify(b[key]));

export function useHistory(layer: string, onLayer: (name: string) => void) {
  const [all, setAll] = useState<All>(() => ({ now: {}, undo: [], redo: [], saves: [{ at: new Date(), kept: {} }] }));

  const change = useCallback((to: (now: Kept) => Kept) => {
    const own = gesture;
    setAll((was) => {
      const now = to(was.now);
      if (!differing(now, was.now).length) return was;
      const isSame = was.undo.at(-1)?.gesture === own && !was.redo.length;
      return { ...was, now, undo: isSame ? was.undo : [...was.undo, { kept: was.now, layer, gesture: own }], redo: [] };
    });
  }, [layer]);

  const step = useCallback((from: 'undo' | 'redo') => {
    const last = all[from].at(-1);
    if (!last) return;
    const to = from === 'undo' ? 'redo' : 'undo';
    setAll({ ...all, now: last.kept, [from]: all[from].slice(0, -1), [to]: [...all[to], { ...last, kept: all.now, gesture: -1 }] });
    // to where it can be seen
    onLayer(last.layer);
  }, [all, onLayer]);

  /** as layer/part/setting */
  const edited = useMemo(() => differing(all.now, all.saves[0]!.kept), [all]);
  const unsaved = edited.length;
  const save = useCallback(() => void (unsaved && setAll({ ...all, saves: [{ at: new Date(), kept: all.now }, ...all.saves].slice(0, MOST_SAVES) })), [all, unsaved]);

  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || event.defaultPrevented) return;
      const key = event.key.toLowerCase();
      const { target } = event;
      if (key === 's' && !event.shiftKey) save();
      // what's typed in a field has an undo of its own
      else if (target instanceof HTMLInputElement && target.type !== 'range' && target.type !== 'checkbox' && target.value) return;
      else if (key === 'z') step(event.shiftKey ? 'redo' : 'undo');
      else if (key === 'y' && !event.shiftKey) step('redo');
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', press);
    return () => window.removeEventListener('keydown', press);
  }, [save, step]);

  return { ...all, edited, unsaved, change, step, save, load: (kept: Kept) => change(() => kept) };
}
export type History = ReturnType<typeof useHistory>;
