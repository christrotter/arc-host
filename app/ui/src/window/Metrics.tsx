// How a keyboard has been over time, what happened by then, and the logs.

import { type ReactNode, useEffect, useMemo, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Check, Segments } from '../controls.tsx';
import { LogLines } from '../logs/Lines.tsx';
import { Logs } from '../logs/Logs.tsx';
import { FIRST_FILTER, type Line, during, lineAt } from '../logs/read.ts';
import { useLog } from '../logs/useLog.ts';
import { hasSeveral, titleOf } from '../store.ts';
import type { Board, ScanMark, Scans } from '../types.ts';
import { Block, Page, Tabs } from './Page.tsx';
import { PerDay } from './PerDay.tsx';
import { MARKS, Timeline, numberOf } from './Timeline.tsx';
import { DETAILS, type Panel, type Range, SCAN_RATE, type View, kept, rangeOf, summaryOf } from './timeline.ts';

const HOUR = 3600;
const PICKS = [
  { title: 'Hour', value: HOUR }, { title: 'Day', value: 24 * HOUR }, { title: 'Week', value: 7 * 24 * HOUR }, { title: 'Month', value: 30 * 24 * HOUR },
  { title: 'All', value: 0 },
];
/** How often what goes on with the time is asked for again, in ms. */
const AGAIN = 10_000;
/** The service is asked once the user stops for this long, in ms. Until then what's there is moved. */
const REST = 120;

const nowIs = () => Math.ceil(Date.now() / 1000);
const when = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
const spanOf = ([from, to]: Range) => `${when.format(from * 1000)} to ${when.format(to * 1000)}`;

/** What it was once it hasn't changed for a while. */
function useRested<T>(value: T, ms: number): T {
  const [rested, setRested] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setRested(value), ms);
    return () => clearTimeout(timer);
  }, [value, ms]);
  return rested;
}

type Part = 'Graphs' | 'Logs';

/** The logs are there without a keyboard too, and without the service. */
export function MetricsPage({ board, empty }: { board: Board | null; empty: ReactNode }) {
  const { store } = useHere();
  const part: Part = useStore().tabs.metrics === 'Logs' ? 'Logs' : 'Graphs';
  const tabs = <Tabs all={['Graphs', 'Logs']} on={part} onPick={(tab) => store.openTabOf('metrics', tab)} />;
  if (part === 'Logs') return <Logs tabs={tabs} />;
  if (board?.id) return <Graphs key={board.id} board={board} tabs={tabs} />;
  return <main className="main whole"><header>{tabs}</header>{empty}</main>;
}

function Graphs({ board, tabs }: { board: Board; tabs: ReactNode }) {
  const state = useStore();
  const [view, setView] = useState<View>({ last: 24 * HOUR });
  /** what it goes back to */
  const [whole, setWhole] = useState<View>(view);
  const [now, setNow] = useState(nowIs);
  const [hidden, setHidden] = useState<Partial<Record<ScanMark['what'], boolean>>>({ layer: true });
  const [more, setMore] = useState<Panel[]>([]);
  const [isOpen, setOpen] = useState(false);
  const [sought, setSought] = useState<ScanMark | null>(null);
  const isPart = 'part' in view;
  useEffect(() => {
    if (isPart) return;
    const timer = setInterval(() => document.hidden || setNow(nowIs()), AGAIN);
    return () => clearInterval(timer);
  }, [isPart]);

  const wanted = useRested(view, REST);
  const part = 'part' in wanted ? wanted.part : 'all' in wanted ? null : [now - wanted.last, now] as const;
  const asked = part && { from: Math.floor(part[0]), to: Math.ceil(part[1]) };
  const scans = useAnswer<Scans>({ do: 'scans', board: board.id, ...asked }, now);
  const minute = Math.floor(now / 60);
  const marks = useAnswer<{ marks: ScanMark[] }>({ do: 'marks', board: board.id }, `${state.told} ${minute}`)?.marks ?? [];
  const title = hasSeveral(state) ? <span className="note">{titleOf(board, state)}</span> : null;
  if (!scans) return <Page tabs={tabs} more={title} isWhole isWide>{null}</Page>;
  const { first } = scans;
  if (first === null) return <Page tabs={tabs} more={title} isWhole isWide><p className="note">No data yet.</p></Page>;

  const range = rangeOf(view, first, now);
  const pick = (last: number) => {
    const next = last ? { last } : { all: true as const };
    setNow(nowIs());
    setView(next);
    setWhole(next);
  };
  const numbers = summaryOf(scans.points, range);
  // in the same order, however they were picked
  const panels = [SCAN_RATE, ...DETAILS.flatMap((group) => group.panels).filter((panel) => more.includes(panel))];
  const toggle = (panel: Panel) => setMore(more.includes(panel) ? more.filter((one) => one !== panel) : [...more, panel]);
  return (
    <Page tabs={tabs} more={title} isWhole isWide>
      <div className="inline tools">
        <Segments label="Time shown" options={PICKS} on={'last' in view ? view.last : 'all' in view ? 0 : null} onPick={pick} />
        {isPart && <span className="note">{spanOf(range)}</span>}
        <span className="grow" />
        <div className="inline graph" role="group" aria-label="Marks on the graphs">
          {MARKS.map(({ what, title: words, colour }) => (
            <span key={what} className="inline mark-of">
              <Check title={words} isOn={!hidden[what]} onSet={(isOn) => setHidden({ ...hidden, [what]: !isOn })} />
              <i className="key-line" style={{ background: colour }} />
            </span>
          ))}
        </div>
      </div>
      <section className="box" aria-label="Graphs">
        <Timeline
          panels={panels} scans={scans} range={range} marks={marks.filter(({ what }) => !hidden[what])} onRange={(to) => setView({ part: kept(to, first, now) })}
          onReset={() => setView(whole)} onMark={setSought} onClose={toggle}
        />
        {!numbers && <p className="note">No data.</p>}
        <Button isSmall isOn={isOpen} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>Details</Button>
        {isOpen && (
          <div className="groups">
            {DETAILS.map((group) => (
              <div key={group.title} role="group" aria-label={group.title}>
                <h3>{group.title}</h3>
                {group.panels.map((panel) => <Check key={panel.title} title={panel.title} isOn={more.includes(panel)} onSet={() => toggle(panel)} />)}
              </div>
            ))}
          </div>
        )}
      </section>
      <LogOf range={range} sought={sought} onFound={() => setSought(null)} />
      <Block title="Summary">
        {!numbers ? <p className="note">No data.</p> : (
          <table className="days summary">
            <tbody>
              <tr><td>Scan rate</td><td className="number">{numberOf(numbers.middle)}</td><td>{numberOf(numbers.least)} to {numberOf(numbers.most)}</td></tr>
              <tr><td>Seconds under {numberOf(scans.floor)}</td><td className="number">{numberOf(numbers.under)}</td><td>of {numberOf(numbers.seconds)}</td></tr>
              <tr><td>Longest scan</td><td className="number">{numberOf(numbers.longestMs)} ms</td><td /></tr>
              <tr><td>Flash time</td><td className="number">{numberOf(numbers.storageMs)} ms</td><td>per second</td></tr>
            </tbody>
          </table>
        )}
      </Block>
      <PerDay board={board} when={minute} />
      <Export board={board} />
    </Page>
  );
}

interface LogOfProps {
  range: Range;
  /** a mark that was clicked, until its line is found */
  sought: ScanMark | null;
  onFound(): void;
}

/** The log of the time that's shown. */
function LogOf({ range, sought, onFound }: LogOfProps) {
  const [filter, setFilter] = useState(FIRST_FILTER);
  const [on, setOn] = useState<Line | null>(null);
  const log = useLog('service');
  const { lines: all, hasOlder, readOlder, isMany } = log;
  const [from, to] = range;
  const lines = useMemo(() => during(all ?? [], [from, to]), [all, from, to]);
  const oldest = all?.find(({ at }) => at !== null)?.at ?? null;
  const goesOn = oldest === null || oldest > from;
  useEffect(() => {
    if (goesOn && hasOlder) readOlder(false);
  }, [goesOn, hasOlder, readOlder]);
  useEffect(() => {
    if (!sought) return;
    const line = lineAt(lines, sought);
    if (line) setOn(line);
    // there may be another file to come
    if (line || !(goesOn && hasOlder && !isMany)) onFound();
  }, [sought, lines, goesOn, hasOlder, isMany, onFound]);
  return (
    <Block title="Log" words={spanOf(range)}>
      <LogLines log={log} lines={lines} filter={filter} onFilter={setFilter} on={on && lines.includes(on) ? on : null} onPick={setOn} goesOn={goesOn} />
    </Block>
  );
}

function Export({ board }: { board: Board }) {
  const { shell, store } = useHere();
  const save = async () => {
    try {
      const to = await shell.folder('Pick a folder for the metrics');
      if (to === null) return;
      const { folder } = await shell.ask<{ folder: string }>({ do: 'exportScans', board: board.id, folder: to });
      await shell.reveal(folder);
    } catch (why) {
      store.tell(why instanceof Error ? why.message : String(why));
    }
  };
  return <Block title="Export"><Button onClick={() => void save()}>Export…</Button></Block>;
}
