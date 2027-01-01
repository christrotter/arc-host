// The service's logs, one of them at a time.

import { type ReactNode, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Segments } from '../controls.tsx';
import type { Debug } from '../types.ts';
import { LogLines } from './Lines.tsx';
import { FIRST_FILTER, KINDS, type Kind, type Line } from './read.ts';
import { useLog } from './useLog.ts';

const DEBUGS: { value: Debug; title: string }[] = [
  { value: 'off', title: 'Off' },
  { value: 'service', title: 'Service' },
  { value: 'keyboard', title: 'Keyboard' },
  { value: 'all', title: 'All' },
];

const NO_LINES: Line[] = [];

export function Logs({ tabs }: { tabs: ReactNode }) {
  const { shell, store } = useHere();
  const { status } = useStore();
  const [kind, setKind] = useState<Kind>('service');
  // it's the same for the next log, but not the next time: a filter that's been forgotten would hide something
  const [filter, setFilter] = useState(FIRST_FILTER);
  const [on, setOn] = useState<Line | null>(null);
  const log = useLog(kind);
  return (
    <main className="main whole">
      <header>{tabs}<span className="grow" /></header>
      <div className="inline">
        <Segments label="Log" options={KINDS} on={kind} onPick={(next) => (setKind(next), setOn(null))} />
        <span className="grow" />
        {/* whose every step is logged too */}
        {status && (
          <>
            <span>Extra debug</span>
            <Segments label="Extra debug" options={DEBUGS} on={status.settings.debug} onPick={(debug) => store.change({ debug })} />
            <Button onClick={() => void shell.reveal(status.logs)}>Open logs folder</Button>
          </>
        )}
      </div>
      <LogLines log={log} lines={log.lines ?? NO_LINES} filter={filter} onFilter={setFilter} on={on} onPick={setOn} hasTags goesOn />
    </main>
  );
}
