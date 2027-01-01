// The Metrics page as round 6 of the review has it: Insights and Logs in one tab, with a made-up day. Every graph here is of
// something that Arc Host already records.

import { type PointerEvent, type ReactNode, useEffect, useMemo, useRef, useState } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { Box } from './fields.tsx';
import { TABS } from './Window.tsx';

/** In minutes: from 20:00 yesterday to 20:00 today. */
type Range = [from: number, to: number];
const DAY: Range = [0, 1440];
const SPANS = [{ title: 'Hour', value: 60 }, { title: '6 hours', value: 360 }, { title: 'Day', value: 1440 }];
const clock = (at: number) => `${String(Math.floor(at / 60 + 20) % 24).padStart(2, '0')}:${String(Math.floor(at) % 60).padStart(2, '0')}`;
const LEAST = 1000;

type Level = 'error' | 'warning' | 'info' | 'debug';
type What = 'Saves' | 'Flashes' | 'Errors' | 'App layers';
interface Entry { at: number; level: Level; tags: string[]; text: string; mark?: What }
const ENTRIES: Entry[] = [
  { at: 42, level: 'info', tags: ['saving'], text: 'saved, 212 ms', mark: 'Saves' },
  { at: 95, level: 'debug', tags: ['layers'], text: 'has Calculator', mark: 'App layers' },
  { at: 131, level: 'debug', tags: ['layers'], text: 'has no app layer', mark: 'App layers' },
  { at: 640, level: 'info', tags: ['boards'], text: 'this keyboard is in use now' },
  { at: 702, level: 'info', tags: ['firmware'], text: '6.12.0 installed on both halves', mark: 'Flashes' },
  { at: 704, level: 'info', tags: ['boards', 'haptic'], text: 'selftest: left (usb): BALL ok, HAPTIC ok, LINK ok, KEYS ok, FLASH ok: all ok' },
  { at: 868, level: 'debug', tags: ['layers'], text: 'has Calculator', mark: 'App layers' },
  { at: 935, level: 'warning', tags: ['wled'], text: 'WLED: it doesn’t answer' },
  { at: 941, level: 'info', tags: ['wled'], text: 'WLED answers again' },
  { at: 1119, level: 'info', tags: ['saving'], text: 'saved, 1,840 ms', mark: 'Saves' },
  { at: 1120, level: 'warning', tags: ['storage'], text: 'copying the files to the other half, 64 sectors' },
  { at: 1121, level: 'error', tags: ['storage'], text: 'the copy to the other half failed, and starts again', mark: 'Errors' },
  { at: 1126, level: 'info', tags: ['storage'], text: 'both halves have the same files' },
  { at: 1290, level: 'info', tags: ['saving'], text: 'saved, 198 ms', mark: 'Saves' },
  { at: 1422, level: 'debug', tags: ['layers'], text: 'has no app layer', mark: 'App layers' },
];
const MARKS: [What, string][] = [['Saves', 'var(--series-3)'], ['Flashes', 'var(--series-4)'], ['Errors', 'var(--danger)'], ['App layers', 'var(--series-5)']];

/** Nobody used it at night. */
const isAway = (at: number) => at > 180 && at < 640;
const isBusy = (at: number) => at >= 1119 && at <= 1126;
const noise = (at: number, of: number) => Math.abs(Math.sin(at * 12.9898 + of * 78.233) * 43758.5453) % 1;
interface Metric { title: string; unit: string; top: number; of(at: number): number }
const SCANS: Metric = { title: 'Scan rate', unit: '', top: 3400, of: (at) => (isBusy(at) ? 620 + 500 * noise(at, 1) : at === 702 ? 850 : 3000 + 110 * noise(at, 1) - (noise(at, 2) > 0.985 ? 1300 : 0)) };
const some = (title: string, unit: string, top: number, usual: number, busy: number): Metric => ({ title, unit, top, of: (at) => (isBusy(at) ? busy * (0.7 + 0.3 * noise(at, top)) : usual * (0.6 + 0.8 * noise(at, top + 1))) });
const MORE: { title: string; all: Metric[] }[] = [
  { title: 'Time', all: [some('Longest scan', ' ms', 8, 1.8, 7.4), some('Flash time', ' ms', 800, 6, 720), some('Longest flash operation', ' ms', 60, 2, 48), some('Idle time', ' ms', 400, 320, 30)] },
  { title: 'Flash', all: [some('Pages written', '', 60, 0.4, 52), some('Sectors erased', '', 12, 0.1, 9), some('Reads', '', 300, 20, 240), some('Data read', ' KB', 200, 8, 160), some('Cache hits', '%', 100, 92, 41)] },
  { title: 'Communication', all: [some('Raw HID packets', '', 40, 3, 32), some('Split transactions', '', 90, 24, 80)] },
];

function useWidth() {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(800);
  useEffect(() => {
    const watch = new ResizeObserver(([entry]) => setWidth(Math.round(entry!.contentRect.width)));
    if (box.current) watch.observe(box.current);
    return () => watch.disconnect();
  }, []);
  return [box, width] as const;
}

const [LEFT, RIGHT] = [48, 20];
interface GraphProps { metric: Metric; range: Range; height: number; marks: Entry[]; over: number | null; onOver(at: number | null): void; onRange(range: Range): void; onMark(entry: Entry): void; onClose?(): void }
function Graph({ metric, range, height, marks, over, onOver, onRange, onMark, onClose }: GraphProps) {
  const [box, width] = useWidth();
  const [from, to] = range;
  const [held, setHeld] = useState<number | null>(null);
  const wide = width - LEFT - RIGHT;
  const xOf = (at: number) => LEFT + ((at - from) / (to - from)) * wide;
  const yOf = (value: number) => height - 20 - (Math.min(value, metric.top) / metric.top) * (height - 30);
  const atOf = (event: PointerEvent) => Math.max(from, Math.min(to, from + ((event.clientX - box.current!.getBoundingClientRect().left - LEFT) / wide) * (to - from)));
  const points = useMemo(() => Array.from({ length: Math.floor(to) - Math.ceil(from) + 1 }, (_, i) => Math.ceil(from) + i).map((at) => ({ at, value: isAway(at) ? null : metric.of(at) })), [from, to, metric]);
  let isOn = false;
  const line = points.map(({ at, value }) => {
    if (value === null) return (isOn = false), '';
    const to = `${isOn ? 'L' : 'M'}${xOf(at).toFixed(1)} ${yOf(value).toFixed(1)}`;
    isOn = true;
    return to;
  }).join('');
  const hasLimit = metric === SCANS;
  const each = [1, 5, 10, 15, 30, 60, 120, 240].find((one) => (to - from) / one <= wide / 90) ?? 240;
  const times = Array.from({ length: Math.floor((to - from) / each) + 1 }, (_, i) => (Math.ceil(from / each) + i) * each).filter((at) => at <= to);
  const near = over === null || isAway(Math.round(over)) ? null : metric.of(Math.round(over));
  return (
    <div ref={box} className="plot">
      <header><h3>{metric.title}</h3><span className="note">{near === null ? '' : `${near.toLocaleString('en', { maximumFractionDigits: near < 100 ? 1 : 0 })}${metric.unit} at ${clock(Math.round(over!))}`}</span><span className="grow" />{onClose && <Button isSmall look="plain" aria-label={`Remove ${metric.title}`} onClick={onClose}>✕</Button>}</header>
      <svg
        width={width} height={height} role="img" aria-label={metric.title}
        onPointerDown={(event) => (event.currentTarget.setPointerCapture(event.pointerId), setHeld(atOf(event)))}
        onPointerMove={(event) => onOver(atOf(event))} onPointerLeave={() => onOver(null)}
        onPointerUp={(event) => {
          const at = atOf(event);
          if (held !== null && Math.abs(xOf(at) - xOf(held)) > 6) onRange(Math.abs(at - held) < 5 ? [(at + held) / 2 - 2.5, (at + held) / 2 + 2.5] : [Math.min(at, held), Math.max(at, held)]);
          setHeld(null);
        }}
        onDoubleClick={() => onRange(DAY)}
      >
        <title>Drag to zoom. Double-click to reset.</title>
        {[0, metric.top / 2, metric.top].map((value) => <g key={value}><line className="rule" x1={LEFT} x2={width - RIGHT} y1={yOf(value)} y2={yOf(value)} /><text x={LEFT - 6} y={yOf(value) + 4} textAnchor="end">{value.toLocaleString('en')}</text></g>)}
        {times.map((at) => <text key={at} x={xOf(at)} y={height - 4} textAnchor="middle">{clock(at)}</text>)}
        {hasLimit && points.map(({ at, value }) => value !== null && value < LEAST && <rect key={at} className="low" x={xOf(at - 0.5)} width={Math.max(2, wide / (to - from))} y={yOf(metric.top)} height={yOf(0) - yOf(metric.top)} />)}
        {hasLimit && <><line className="limit" x1={LEFT} x2={width - RIGHT} y1={yOf(LEAST)} y2={yOf(LEAST)} /><text x={LEFT + 6} y={yOf(LEAST) + 14}>Minimum: 1,000</text></>}
        <path d={line} />
        {held !== null && over !== null && <rect className="picked" x={Math.min(xOf(held), xOf(over))} width={Math.abs(xOf(over) - xOf(held))} y={0} height={height - 20} />}
        {over !== null && <line className="here" x1={xOf(over)} x2={xOf(over)} y1={8} y2={height - 20} />}
        {marks.filter(({ at }) => at >= from && at <= to).map((one) => {
          const colour = MARKS.find(([what]) => what === one.mark)![1];
          return (
            <g key={one.at} className="mark" role="button" aria-label={`${clock(one.at)} ${one.text}`} style={{ stroke: colour, fill: colour }} onPointerDown={(event) => event.stopPropagation()} onClick={() => onMark(one)}>
              <title>{one.text}</title>
              <rect className="reach" x={xOf(one.at) - 6} width={12} y={0} height={height - 20} /><line x1={xOf(one.at)} x2={xOf(one.at)} y1={8} y2={height - 20} /><path d={`M${xOf(one.at) - 5} 2h10l-5 8z`} />
            </g>
          );
        })}
      </svg>
    </div>
  );
}

const LEVELS: [Level, string][] = [['error', 'Error'], ['warning', 'Warn'], ['info', 'Info'], ['debug', 'Debug']];

/** The newest is at the top. */
function Log({ entries, picked, onPick, isWhole }: { entries: Entry[]; picked: Entry | null; onPick(entry: Entry | null): void; isWhole?: boolean }) {
  const [levels, setLevels] = useState<Level[]>(['error', 'warning', 'info']);
  const [tag, setTag] = useState<string | null>(null);
  const [typed, setTyped] = useState('');
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => list.current?.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' }), [picked]);
  const wanted = typed.trim().toLowerCase();
  // one that was picked on the graph is there, whatever the filters say
  const shown = entries.filter((one) => one === picked || (levels.includes(one.level) && (!tag || one.tags.includes(tag)) && (!wanted || one.text.toLowerCase().includes(wanted)))).toReversed();
  const hidden = entries.length - shown.length;
  return (
    <>
      <div className="add">
        {LEVELS.map(([level, title]) => <Button key={level} isSmall className={`level is-${level}`} isOn={levels.includes(level)} aria-pressed={levels.includes(level)} onClick={() => setLevels(levels.includes(level) ? levels.filter((one) => one !== level) : [...levels, level])}>{title}</Button>)}
        {isWhole && <>{[null, ...[...new Set(ENTRIES.flatMap(({ tags }) => tags))].sort()].map((one) => <Button key={one ?? ''} isSmall isOn={tag === one} aria-pressed={tag === one} onClick={() => setTag(one)}>{one ?? 'All'}</Button>)}</>}
        <input className="field-text" type="search" placeholder="Search" aria-label="Search the log" value={typed} onChange={({ target }) => setTyped(target.value)} onKeyDown={({ key }) => key === 'Escape' && setTyped('')} />
      </div>
      <ul ref={list} className={names({ entries: true, whole: isWhole })}>
        {shown.map((one) => (
          <li key={one.at}>
            <button type="button" className={`entry is-${one.level}`} aria-current={one === picked || undefined} onClick={() => onPick(one === picked ? null : one)}>
              <span>{clock(one.at)}</span><span>{one.tags.join(' ')}</span><b>{one.text}</b>
            </button>
          </li>
        ))}
        {!shown.length && <li className="note">{entries.length ? 'No match.' : 'No logs.'}</li>}
      </ul>
      {hidden > 0 && <p className="note">{hidden} hidden by filters.</p>}
    </>
  );
}

const DAYS = Array.from({ length: 14 }, (_, i) => i + 18);
const DAILY = [
  { title: 'Saves', unit: '', most: 9 }, { title: 'Save time', unit: ' ms', most: 420 }, { title: 'Seconds under 1,000', unit: ' s', most: 14 }, { title: 'Time in use', unit: ' h', most: 11 }, { title: 'Reconnects', unit: '', most: 5 },
  { title: 'Errors', unit: '', most: 6 }, { title: 'WLED dropouts', unit: '', most: 4 }, { title: 'Distance rolled', unit: ' m', most: 12 }, { title: 'Mouse clicks', unit: '', most: 2400 },
];
const APPS: [string, number][] = [['No app layer', 214], ['Calculator', 96], ['Notes', 71], ['Terminal', 38]];

function PerDay() {
  const [title, setTitle] = useState(DAILY[0]!.title);
  const one = DAILY.find((it) => it.title === title)!;
  const k = DAILY.indexOf(one);
  const bars = DAYS.map((day) => Math.round(one.most * (0.25 + 0.75 * noise(day, k + 5))));
  return (
    <div className="side-by-side">
      <Box title="Per day">
        <select className="field-text" aria-label="Per day" value={title} onChange={({ target }) => setTitle(target.value)}>{DAILY.map((it) => <option key={it.title}>{it.title}</option>)}</select>
        <div className="bars" role="img" aria-label={`${title}, each day`}>{bars.map((value, i) => <div key={DAYS[i]} title={`Dec ${DAYS[i]}: ${value.toLocaleString('en')}${one.unit}`}><i style={{ height: `${(value / one.most) * 90}px` }} /><span>{DAYS[i]}</span></div>)}</div>
        <p className="note">Today: {bars.at(-1)!.toLocaleString('en')}{one.unit}</p>
      </Box>
      <Box title="Time per app layer">
        <ul className="lines shares">{APPS.map(([app, minutes]) => <li key={app}><span>{app}</span><i style={{ width: `${(minutes / APPS[0]![1]) * 100}%` }} /><span>{Math.floor(minutes / 60)} h {minutes % 60} min</span></li>)}</ul>
      </Box>
    </div>
  );
}

export function Metrics({ start = 'Graphs' }: { start?: string }) {
  const [page, setPage] = useState(start);
  return (
    <div className="frame app devices whole">
      <div className="bar"><b>Arc Host</b><span className="state">Connected</span><nav>{TABS.map((one) => <span key={one} className={one === 'Metrics' ? 'on' : ''}>{one}</span>)}</nav></div>
      <header className="strip">
        <div className="which"><Segments isTabs label="Pages" options={['Graphs', 'Logs'].map((one) => ({ value: one, title: one }))} on={page} onPick={setPage} /></div>
      </header>
      <main>
        <div className="things wide graph" hidden={page !== 'Graphs'}><Graphs /></div>
        <div className="things wide graph" hidden={page !== 'Logs'}><Logs /></div>
      </main>
    </div>
  );
}

function Graphs() {
  const [range, setRange] = useState<Range>(DAY);
  const [over, setOver] = useState<number | null>(null);
  const [marks, setMarks] = useState<What[]>(['Saves', 'Flashes', 'Errors']);
  const [more, setMore] = useState<string[]>([]);
  const [isOpen, setOpen] = useState(false);
  const [picked, setPicked] = useState<Entry | null>(null);
  const [from, to] = range;
  const shown = ENTRIES.filter((one) => one.mark && marks.includes(one.mark));
  const graph = { range, over, onOver: setOver, onRange: setRange, marks: shown, onMark: setPicked };
  const on = to === DAY[1] ? SPANS.find(({ value }) => value === to - from)?.value ?? null : null;
  const values = Array.from({ length: Math.floor(to - from) + 1 }, (_, i) => Math.ceil(from) + i).filter((at) => at <= to && !isAway(at)).map((at) => SCANS.of(at)).sort((a, b) => a - b);
  const number = (value = 0) => Math.round(value).toLocaleString('en');
  const row = (title: string, value: string, words: ReactNode) => <tr><td>{title}</td><td className="number">{value}</td><td>{words}</td></tr>;
  return (
    <>
      <div className="add tools">
        <Segments label="Time shown" options={SPANS} on={on} onPick={(value) => setRange([DAY[1] - value, DAY[1]])} />
        {on === null && <span className="note">{clock(from)} to {clock(to)}</span>}
        <span className="grow" />
        {MARKS.map(([what, colour]) => <label key={what} className="check"><input type="checkbox" checked={marks.includes(what)} onChange={() => setMarks(marks.includes(what) ? marks.filter((one) => one !== what) : [...marks, what])} /><i className="key-line" style={{ background: colour }} /> {what}</label>)}
      </div>
      <section className="box graphs">
        <Graph metric={SCANS} height={200} {...graph} />
        {MORE.flatMap(({ all }) => all).filter(({ title }) => more.includes(title)).map((one) => <Graph key={one.title} metric={one} height={110} {...graph} onClose={() => setMore(more.filter((it) => it !== one.title))} />)}
        <Button isSmall isOn={isOpen} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>Details</Button>
        {isOpen && <div className="groups">{MORE.map(({ title, all }) => <div key={title}><h3>{title}</h3>{all.map((one) => <label key={one.title} className="check"><input type="checkbox" checked={more.includes(one.title)} onChange={() => setMore(more.includes(one.title) ? more.filter((it) => it !== one.title) : [...more, one.title])} /> {one.title}</label>)}</div>)}</div>}
      </section>
      <Box title="Log" value={`${clock(from)} to ${clock(to)}`}><Log entries={ENTRIES.filter(({ at }) => at >= from && at <= to)} picked={picked} onPick={setPicked} /></Box>
      <Box title="Summary">
        <table className="days"><tbody>
          {row('Scan rate', number(values[Math.floor(values.length / 2)]), `${number(values[0])} to ${number(values.at(-1))}`)}
          {row('Seconds under 1,000', number(values.filter((one) => one < LEAST).length * 11), `of ${number(values.length * 60)}`)}
          {row('Longest scan', '7.4 ms', '')}
          {row('Flash time', '32.3 ms', 'per second')}
        </tbody></table>
      </Box>
      <PerDay />
      <Box title="Export"><div className="add"><Button>Export…</Button></div></Box>
    </>
  );
}

function Logs() {
  const [log, setLog] = useState('Service');
  const [picked, setPicked] = useState<Entry | null>(null);
  const [debug, setDebug] = useState('Off');
  return (
    <>
      <div className="add tools"><Segments label="Log" options={['Service', 'Builds', 'Save tests'].map((one) => ({ value: one, title: one }))} on={log} onPick={(one) => (setLog(one), setPicked(null))} /><span className="grow" /><span>Extra debug</span><Segments label="Extra debug" options={['Off', 'Service', 'Keyboard', 'All'].map((one) => ({ value: one, title: one }))} on={debug} onPick={setDebug} /><Button>Open logs folder</Button></div>
      <section className="box">
        <Log key={log} isWhole entries={log === 'Service' ? ENTRIES : []} picked={picked} onPick={setPicked} />
        {picked && <dl className="all-of-it">{[['time', clock(picked.at)], ['level', picked.level], ['tags', picked.tags.join(', ')], ['text', picked.text]].map(([name, value]) => <div key={name}><dt>{name}</dt><dd>{value}</dd></div>)}</dl>}
      </section>
    </>
  );
}
