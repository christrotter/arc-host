// The service's logs: which ones there are, and one of them, which goes on as it's written.

import { type Ref, useCallback, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Segments, Text, names } from '../controls.tsx';
import type { Log } from '../shell.ts';
import type { Debug } from '../types.ts';
import { Item, Side } from '../window/Side.tsx';
import {
  FIRST_FILTER, type Filter, LEVELS, type Level, type Line, type Table, details, filtered, find, kindOf, marked, read, sizeOf, tagsOf,
  toggled, widths,
} from './read.ts';

/** Between two looks at the files, in ms. */
const AGAIN = 1000;
/** A line's height in points, as in the style sheet. */
const ROW = 22;
/** How many are drawn beyond what's in sight. */
const SPARE = 12;

const LEVEL_TITLES: Record<Level, string> = { error: 'Error', warning: 'Warn', info: 'Info', debug: 'Debug' };

const minute = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
const day = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });
const clock = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23' });

/** A line's own time, as this computer has it. */
function momentOf(time: string | number | null): string {
  const date = new Date(typeof time === 'number' ? time * 1000 : (time ?? NaN));
  return Number.isNaN(date.getTime()) ? '' : `${day.format(date)} ${clock.format(date)}`;
}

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

export function Logs() {
  const { shell } = useHere();
  const { status } = useStore();
  const [all, setAll] = useState<Log[] | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  // it's the same for the next log, but not the next time: a filter that's been forgotten would hide something
  const [filter, setFilter] = useState(FIRST_FILTER);
  useAgain(useCallback(async () => {
    const found = await shell.logs();
    setAll(found.toSorted((a, b) => kindOf(a.name).order - kindOf(b.name).order));
  }, [shell]));
  const on = all?.find(({ name }) => name === picked) ?? all?.[0];
  return (
    <>
      <Side
        label="Logs" on={on?.name ?? null}
        foot={<Button disabled={!status || !on} onClick={() => void shell.reveal(`${status!.logs}/${on!.name}`)}>Show the file</Button>}
      >
        {all?.map(({ name, size, changed }) => (
          <Item
            key={name} id={name} title={kindOf(name).title} words={`${sizeOf(size)}, until ${minute.format(changed * 1000)}`}
            isOn={name === on?.name} onShow={() => setPicked(name)}
          />
        ))}
        {all?.length === 0 && <p className="none">None yet.</p>}
      </Side>
      {on ? <LogPage key={on.name} name={on.name} filter={filter} onFilter={setFilter} /> : <main className="main" />}
    </>
  );
}

const NO_LINES: Line[] = [];

/** A log as it is now, and what's added to it. */
function useLog(name: string): Table | null {
  const { shell, store } = useHere();
  const [table, setTable] = useState<Table | null>(null);
  const to = useRef(0);
  const nameOf = useCallback((board: string) => {
    const found = store.get().status?.boards.find(({ id, serial }) => id === board || serial === board);
    return found?.product ?? board.slice(0, 8);
  }, [store]);
  useAgain(useCallback(async () => {
    const part = await shell.log(name, to.current);
    const isNew = part.from < to.current || to.current === 0;
    to.current = part.to;
    if (isNew || part.text) setTable((before) => read(isNew ? null : before, part.text, nameOf));
  }, [shell, name, nameOf]));
  return table;
}

const DEBUGS: { value: Debug; title: string }[] = [
  { value: 'off', title: 'Off' },
  { value: 'service', title: 'Service' },
  { value: 'keyboard', title: 'Keyboard' },
  { value: 'all', title: 'All' },
];

/** Whose every step is logged too. */
function ExtraDebug() {
  const { store } = useHere();
  const { status } = useStore();
  if (!status) return null;
  return (
    <div className="inline">
      <span>Extra debug</span>
      <Segments label="Extra debug" options={DEBUGS} on={status.settings.debug} onPick={(debug) => store.change({ debug })} />
    </div>
  );
}

interface FiltersProps {
  filter: Filter;
  tags: string[];
  onFilter(filter: Filter): void;
}

function Filters({ filter, tags, onFilter }: FiltersProps) {
  const pickTags = (now: Set<string>) => onFilter({ ...filter, tags: now });
  return (
    <div className="filters">
      <div className="chips" role="group" aria-label="Levels">
        {LEVELS.map((level) => (
          <Button
            key={level} isSmall isOn={filter.levels.has(level)} aria-pressed={filter.levels.has(level)} className={`level is-${level}`}
            onClick={() => onFilter({ ...filter, levels: toggled(filter.levels, level) })}
          >
            {LEVEL_TITLES[level]}
          </Button>
        ))}
      </div>
      {tags.length > 0 && (
        <div className="chips" role="group" aria-label="Tags">
          <Button isSmall isOn={filter.tags.size === 0} aria-pressed={filter.tags.size === 0} onClick={() => pickTags(new Set())}>All</Button>
          {tags.map((tag) => (
            <Button
              key={tag} isSmall isOn={filter.tags.has(tag)} aria-pressed={filter.tags.has(tag)}
              onClick={() => pickTags(toggled(filter.tags, tag))}
            >
              {tag}
            </Button>
          ))}
        </div>
      )}
      <ExtraDebug />
    </div>
  );
}

interface LogPageProps {
  name: string;
  filter: Filter;
  onFilter(filter: Filter): void;
}

function LogPage({ name, filter, onFilter }: LogPageProps) {
  const table = useLog(name);
  const [typed, setTyped] = useState('');
  /** the line that's looked at, and which of those with the search in them */
  const [line, setLine] = useState<Line | null>(null);
  const list = useRef<ListHandle>(null);

  const all = table?.lines ?? NO_LINES;
  const hasLevels = useMemo(() => all.some(({ level }) => level), [all]);
  // one that's picked stays there, also in a log that has none of it
  const tags = useMemo(() => [...new Set([...tagsOf(all), ...filter.tags])].sort(), [all, filter.tags]);
  const lines = useMemo(() => (hasLevels ? filtered(all, filter) : all), [all, hasLevels, filter]);
  const found = useMemo(() => find(lines, typed), [lines, typed]);
  const now = line ? found.indexOf(lines.indexOf(line)) : -1;

  const show = (index: number | undefined) => {
    if (index === undefined) return;
    setLine(lines[index]!);
    list.current?.show(index);
  };
  // the newest first, and from there to the one before it
  const step = (by: number) => show(found.at(now < 0 ? -1 : (now + by) % found.length));
  useEffect(() => {
    if (typed.trim()) show(found.at(-1));
  }, [typed]);
  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() !== 'g' || !event.metaKey || found.length === 0) return;
      step(event.shiftKey ? 1 : -1);
      event.preventDefault();
    };
    window.addEventListener('keydown', pressed);
    return () => window.removeEventListener('keydown', pressed);
  });

  return (
    <main className="main">
      <header className="searched">
        <h1>{kindOf(name).title}</h1>
        <span className="when">{name}</span>
        <Text
          value={typed} placeholder="Search" aria-label="Search the log" data-search onType={setTyped}
          onKeyDown={(event) => {
            if (event.key === 'Enter') step(event.shiftKey ? 1 : -1);
          }}
        />
        <span className="count">{typed.trim() && (found.length === 0 ? 'none' : `${now + 1} of ${found.length}`)}</span>
        <Button isSmall disabled={found.length === 0} title="The one before it. Return" aria-label="The one before it" onClick={() => step(-1)}>▲</Button>
        <Button isSmall disabled={found.length === 0} title="The one after it. ⇧Return" aria-label="The one after it" onClick={() => step(1)}>▼</Button>
      </header>
      {hasLevels && <Filters filter={filter} tags={tags} onFilter={onFilter} />}
      {all.length > 0 && lines.length === 0 && (
        <p className="note hidden-lines" role="status">Nothing here. The levels and tags above hide {all.length} lines.</p>
      )}
      {table && (
        <Lines table={table} lines={lines} typed={typed} on={line} handle={list} onPick={(one) => setLine(one === line ? null : one)} />
      )}
      {table && line && (
        <dl className="picked">
          {details(table, line).map(([title, words]) => <div key={title}><dt>{title}</dt><dd>{words}</dd></div>)}
        </dl>
      )}
    </main>
  );
}

interface ListHandle {
  show(index: number): void;
}

interface LinesProps {
  table: Table;
  /** those of its lines that are listed */
  lines: Line[];
  typed: string;
  on: Line | null;
  handle: Ref<ListHandle>;
  onPick(line: Line): void;
}

/** Only what's in sight is drawn: a log can have tens of thousands of lines. */
function Lines({ table, lines, typed, on, handle, onPick }: LinesProps) {
  const box = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState({ top: 0, height: 0 });
  /** it goes on with the log for as long as the user is at its end */
  const isAtEnd = useRef(true);
  const measure = useCallback(() => {
    const { scrollTop, clientHeight, scrollHeight } = box.current!;
    isAtEnd.current = scrollTop + clientHeight >= scrollHeight - ROW;
    setSeen({ top: scrollTop, height: clientHeight });
  }, []);
  useLayoutEffect(() => {
    const resized = () => {
      if (isAtEnd.current) box.current!.scrollTop = box.current!.scrollHeight;
      measure();
    };
    const watch = new ResizeObserver(resized);
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [measure]);
  useLayoutEffect(() => {
    if (isAtEnd.current) box.current!.scrollTop = box.current!.scrollHeight;
    measure();
  }, [lines, measure]);
  useImperativeHandle(handle, () => ({
    show(index) {
      const { scrollTop, clientHeight } = box.current!;
      const top = index * ROW;
      if (top < scrollTop || top + 2 * ROW > scrollTop + clientHeight) box.current!.scrollTop = top - clientHeight / 2;
    },
  }), []);

  const wide = useMemo(() => widths(table), [table]);
  const cell = (text: string, i: number) => (
    <span key={i} className="cell" style={table.columns ? { width: `${wide[i]! + 1}ch` } : undefined}>
      {marked(text, typed).map((part, n) => (n % 2 ? <mark key={n}>{part}</mark> : part))}
    </span>
  );
  const first = Math.max(0, Math.floor(seen.top / ROW) - SPARE);
  const last = Math.ceil((seen.top + seen.height) / ROW) + SPARE;
  return (
    <div className={names({ log: true, columns: table.columns })} ref={box} tabIndex={0} onScroll={measure}>
      {table.columns && (
        <div className="line head">
          <span className="time">time</span>
          {table.columns.filter((name) => name !== 'time').map((name, i) => cell(name, i))}
        </div>
      )}
      <div className="all" style={{ height: lines.length * ROW }}>
        <div style={{ transform: `translateY(${first * ROW}px)` }}>
          {lines.slice(first, last).map((line, i) => (
            <div
              key={first + i} className={names({ line: true, [`is-${line.level}`]: line.level, on: line === on })} onClick={() => onPick(line)}
            >
              <span className="time">{momentOf(line.time)}</span>
              {line.cells.map(cell)}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
