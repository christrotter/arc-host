// The lines of a log with the newest at the top, and what of them is shown.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';

import { Button, Text, names } from '../controls.tsx';
import { type Filter, LEVELS, type Level, type Line, details, filtered, marked, tagsOf, toggled } from './read.ts';
import type { LogNow } from './useLog.ts';

/** A line's height in points, as in the style sheet. */
const ROW = 22;
/** How many are drawn beyond what's in sight. */
const SPARE = 12;

const LEVEL_TITLES: Record<Level, string> = { error: 'Error', warning: 'Warn', info: 'Info', debug: 'Debug' };

const day = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });
const clock = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23' });

const momentOf = (at: number | null) => (at === null ? '' : `${day.format(at * 1000)} ${clock.format(at * 1000)}`);

interface LogLinesProps {
  log: LogNow;
  /** those of its lines that there's room for here, the first first */
  lines: Line[];
  filter: Filter;
  onFilter(filter: Filter): void;
  on: Line | null;
  onPick(line: Line | null): void;
  /** it can also be filtered by what the lines are about */
  hasTags?: boolean;
  /** whether there can be older ones than these */
  goesOn: boolean;
}

export function LogLines({ log, lines, filter, onFilter, on, onPick, hasTags, goesOn }: LogLinesProps) {
  const [typed, setTyped] = useState('');
  const hasLevels = useMemo(() => lines.some(({ level }) => level), [lines]);
  // one that's picked stays there, also in a log that has none of it
  const tags = useMemo(() => (hasTags ? [...new Set([...tagsOf(lines), ...filter.tags])].sort() : []), [hasTags, lines, filter.tags]);
  const shown = useMemo(() => {
    const all = new Set(filtered(lines, hasTags ? filter : { ...filter, tags: new Set() }, typed));
    // one that was picked on a graph is there, whatever the filters say
    return lines.filter((line) => line === on || all.has(line)).reverse();
  }, [lines, hasTags, filter, typed, on]);
  const hidden = lines.length - shown.length;
  const pickTags = (now: Set<string>) => onFilter({ ...filter, tags: now });
  const isOlderThere = goesOn && log.hasOlder;
  const { readOlder } = log;
  return (
    <>
      <div className="filters">
        {hasLevels && (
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
        )}
        {tags.length > 0 && (
          <div className="chips" role="group" aria-label="Tags">
            <Button isSmall isOn={filter.tags.size === 0} aria-pressed={filter.tags.size === 0} onClick={() => pickTags(new Set())}>All</Button>
            {tags.map((tag) => (
              <Button key={tag} isSmall isOn={filter.tags.has(tag)} aria-pressed={filter.tags.has(tag)} onClick={() => pickTags(toggled(filter.tags, tag))}>
                {tag}
              </Button>
            ))}
          </div>
        )}
        <Text
          value={typed} placeholder="Search" aria-label="Search the log" data-search onType={setTyped}
          onKeyDown={(event) => {
            if (event.key !== 'Escape' || !typed) return;
            setTyped('');
            event.preventDefault();
          }}
        />
      </div>
      <List lines={shown} typed={typed} on={on} onPick={(line) => onPick(line === on ? null : line)} onEnd={isOlderThere ? () => readOlder(false) : undefined}>
        {log.lines && shown.length === 0 && !(isOlderThere && !log.isMany) && <p className="note none">{lines.length ? 'No match.' : 'No logs.'}</p>}
      </List>
      {(hidden > 0 || (isOlderThere && log.isMany)) && (
        <div className="inline after">
          {hidden > 0 && <span className="note" role="status">{hidden.toLocaleString()} hidden by filters.</span>}
          {isOlderThere && log.isMany && <Button isSmall onClick={() => readOlder(true)}>Load older</Button>}
        </div>
      )}
      {on && (
        <dl className="picked">
          {details(on).map(([title, words]) => <div key={title}><dt>{title}</dt><dd>{words}</dd></div>)}
        </dl>
      )}
    </>
  );
}

interface ListProps {
  /** the newest first */
  lines: Line[];
  typed: string;
  on: Line | null;
  onPick(line: Line): void;
  /** its end is in sight */
  onEnd?(): void;
  children: React.ReactNode;
}

/** Only what's in sight is drawn: a log can have tens of thousands of lines. */
function List({ lines, typed, on, onPick, onEnd, children }: ListProps) {
  const box = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState({ top: 0, height: 0 });
  /** the first line in sight, and how far it's out of it. What's new comes in over it without moving it */
  const held = useRef<{ line: Line | undefined; by: number }>({ line: undefined, by: 0 });
  const all = useRef(lines);
  const measure = useCallback(() => {
    const { scrollTop: top, clientHeight: height } = box.current!;
    held.current = { line: top > 0 ? all.current[Math.floor(top / ROW)] : undefined, by: top % ROW };
    setSeen((before) => (before.top === top && before.height === height ? before : { top, height }));
  }, []);
  useLayoutEffect(() => {
    const watch = new ResizeObserver(measure);
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [measure]);
  useLayoutEffect(() => {
    all.current = lines;
    const { line, by } = held.current;
    const at = line ? lines.indexOf(line) : -1;
    if (at >= 0) box.current!.scrollTop = at * ROW + by;
    measure();
  }, [lines, measure]);
  useEffect(() => {
    const index = on ? all.current.indexOf(on) : -1;
    if (index < 0) return;
    const { scrollTop, clientHeight } = box.current!;
    const top = index * ROW;
    if (top < scrollTop || top + ROW > scrollTop + clientHeight) box.current!.scrollTop = top - clientHeight / 2;
    box.current!.scrollIntoView({ block: 'nearest' });
  }, [on]);
  const first = Math.max(0, Math.floor(seen.top / ROW) - SPARE);
  const last = Math.ceil((seen.top + seen.height) / ROW) + SPARE;
  const isEnd = seen.height > 0 && last >= lines.length;
  useEffect(() => {
    if (isEnd) onEnd?.();
  });
  return (
    <div className="log" ref={box} tabIndex={0} role="group" aria-label="Log" onScroll={measure}>
      <div className="all" style={{ height: lines.length * ROW }}>
        <div style={{ transform: `translateY(${first * ROW}px)` }}>
          {lines.slice(first, last).map((line, i) => (
            <div key={first + i} className={names({ line: true, [`is-${line.level}`]: line.level, on: line === on })} onClick={() => onPick(line)}>
              <span className="time">{momentOf(line.at)}</span>
              {line.cells.map((text, k) => (
                <span key={k} className="cell">{marked(text, typed).map((part, n) => (n % 2 ? <mark key={n}>{part}</mark> : part))}</span>
              ))}
            </div>
          ))}
        </div>
      </div>
      {children}
    </div>
  );
}
