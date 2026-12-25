import { useEffect, useRef } from 'react';

const HELD = { Meta: 'command', Shift: 'shift', Alt: 'option', Control: 'control' } as const;

/**
 * While it's on, a key that's pressed is told and does nothing else. It's told with the modifiers that are held. A
 * modifier by itself counts once it's let go with nothing else pressed. Esc ends it, and so does another window.
 */
export function useRecorder(isOn: boolean, onKey: (key: string, held: string[]) => void, onEnd: () => void) {
  const told = useRef({ onKey, onEnd });
  told.current = { onKey, onEnd };
  useEffect(() => {
    if (!isOn) return;
    /** the modifier that went down last, with nothing after it */
    let last = '';
    const record = (event: KeyboardEvent) => {
      last = '';
      const held = [event.ctrlKey && 'control', event.altKey && 'option', event.shiftKey && 'shift', event.metaKey && 'command'];
      told.current.onKey(event.code, held.filter((one) => one !== false));
    };
    const only = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    const down = (event: KeyboardEvent) => {
      only(event);
      if (event.key in HELD) last = event.code;
      else if (event.key === 'Escape' && !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey) told.current.onEnd();
      else if (!event.repeat) record(event);
    };
    const up = (event: KeyboardEvent) => {
      only(event);
      if (last && event.code === last) record(event);
    };
    const end = () => told.current.onEnd();
    window.addEventListener('keydown', down, true);
    window.addEventListener('keyup', up, true);
    window.addEventListener('blur', end);
    return () => {
      window.removeEventListener('keydown', down, true);
      window.removeEventListener('keyup', up, true);
      window.removeEventListener('blur', end);
    };
  }, [isOn]);
}
