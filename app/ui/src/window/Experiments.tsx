// What's been found out about the trackballs: how much worse each rolls than when it was clean, and what that's from.

import { type KeyboardEvent, type PointerEvent, type ReactNode, useEffect, useRef, useState } from 'react';

import { useAnswer } from '../context.ts';
import { Button, Segments, names } from '../controls.tsx';
import type { BallCare, Board, Measure, Trackball, Wear, WearPoint } from '../types.ts';
import { dayOf, lengthOf, timeOf } from './days.ts';
import { dateOf, dayTicks, nearest, numberOf, pathOf, scale, ticks } from './graph.ts';
import { Block } from './Page.tsx';

type Along = 'days' | 'distance';

const ALONG: { value: Along; title: string }[] = [
  { value: 'days', title: 'Days' },
  { value: 'distance', title: 'Distance rolled' },
];
const SPANS = [{ value: false, title: 'Since cleaning' }, { value: true, title: 'All' }];

const colourOf = (i: number) => `var(--series-${i + 1})`;
const percent = (worse: number) => `${worse > 0 ? '+' : worse < 0 ? '−' : ''}${Math.abs(worse).toFixed(Math.abs(worse) < 10 ? 1 : 0)}%`;
const amount = (value: number, unit: string) => `${value.toLocaleString(undefined, { maximumFractionDigits: value < 100 ? 1 : 0 })}${unit === '%' ? '' : ' '}${unit}`;

export function Experiments({ now, board, done }: { now: Trackball; board: Board; done: number }) {
  const [ball, setBall] = useState<BallCare['ball']>('right');
  const [along, setAlong] = useState<Along>('days');
  const [isAll, setAll] = useState(false);
  const [open, setOpen] = useState<string | null>(null);
  const [hidden, setHidden] = useState<Record<string, boolean>>({});
  // a ball that rolls has something new each second, and a graph of weeks hasn't
  const minute = Math.floor((now.days.at(-1)?.[ball].ms ?? 0) / 10_000);
  const wear = useAnswer<{ balls: Wear[] }>({ do: 'wear', board: board.id }, `${now.today} ${now.days.length} ${minute} ${done}`)
    ?.balls.find((one) => one.ball === ball);
  if (!wear) return null;
  const at = wear.measures.findIndex(({ id }) => id === open);
  const opened = wear.measures[at];
  const isShown = (measure: Measure) => !(hidden[measure.id] ?? !measure.isShown);
  const cycle = Math.max(0, ...wear.measures.flatMap(({ points }) => points.map((point) => point.cycle)));
  const last = wear.cleaned.at(-1);
  // right after a cleaning there's nothing yet, which is what to show then
  const isIn = (point: WearPoint) => isAll || (!last || point.date > last) && point.cycle === cycle;
  const pick = (
    <div className="wear-picks">
      <Segments label="Ball" options={now.balls.map(({ ball: value, title }) => ({ value, title }))} on={ball} onPick={setBall} />
      <Segments label="Along" options={ALONG} on={along} onPick={setAlong} />
      <Segments label="From" options={SPANS} on={isAll} onPick={setAll} />
    </div>
  );
  const graph = { wear, along, isAll, isIn };
  return (
    <>
      {pick}
      {opened ? (
        <Block title={opened.title} words={opened.words} more={<Button isSmall onClick={() => setOpen(null)}>All measures</Button>}>
          <Graph {...graph} series={[{ measure: opened, colour: colourOf(at) }]} isOwn />
          {opened.id !== 'slow' && <Flick wear={wear} colour={colourOf(at)} />}
        </Block>
      ) : (
        <Block title="Compared with clean" words={`Up is worse. Each line is the middle of 7 days, and clean is the first ${wear.cleanDays} days${last ? ' after a cleaning' : ''}`}>
          <Graph
            {...graph}
            series={wear.measures.map((measure, i) => ({ measure, colour: colourOf(i) })).filter(({ measure }) => isShown(measure))}
          />
          <div className="chips wear" role="group" aria-label="Lines on the graph">
            {wear.measures.map((measure, i) => (
              <Button
                key={measure.id} isSmall aria-pressed={isShown(measure)} className={names({ off: !isShown(measure) })}
                title={measure.words} onClick={() => setHidden({ ...hidden, [measure.id]: isShown(measure) })}
              >
                <i className="key-line" style={{ background: colourOf(i) }} />{measure.title}
              </Button>
            ))}
          </div>
        </Block>
      )}
      <Block title="Measures" words="Among flicks that got about as fast, so a day of quick ones isn’t taken for a clean ball">
        <table className="days">
          <thead>
            <tr><th>Measure</th><th className="number">Days</th><th className="number">When clean</th><th>Now</th><th /></tr>
          </thead>
          <tbody>
            {wear.measures.map((measure) => (
              <tr key={measure.id}>
                <td>{measure.title}</td>
                <td className="number">{measure.days}</td>
                <td className="number">{measure.clean === null ? '–' : amount(measure.clean, measure.unit)}</td>
                <td>{measure.state}</td>
                <td className="number"><Button isSmall disabled={measure.id === open} onClick={() => setOpen(measure.id)}>Open</Button></td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="note">It isn’t known yet which of these are about dirt. Those will get worse slowly, and jump back when you clean the ball.</p>
      </Block>
      <Recorded now={now} />
    </>
  );
}

const HEIGHT = 240;
const [LEFT, RIGHT, TOP, BOTTOM] = [52, 14, 22, 24];

/** How wide an element is, as that changes. */
function useWidth() {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(600);
  useEffect(() => {
    const watch = new ResizeObserver(([entry]) => setWidth(Math.round(entry!.contentRect.width)));
    if (box.current) watch.observe(box.current);
    return () => watch.disconnect();
  }, []);
  return [box, width] as const;
}

interface GraphProps {
  wear: Wear;
  along: Along;
  isAll: boolean;
  isIn(point: WearPoint): boolean;
  series: { measure: Measure; colour: string }[];
  /** in the measure's own unit, a dot for each day */
  isOwn?: boolean;
}

function Graph({ wear, along, isAll, isIn, series, isOwn }: GraphProps) {
  const [box, width] = useWidth();
  /** the day that's pointed at */
  const [over, setOver] = useState<string | null>(null);
  const xOf = (point: { date: string; rolled: number; total: number }) =>
    along === 'days' ? numberOf(point.date) : (isAll ? point.total : point.rolled) / 1000;
  const drawn = series.map(({ measure, colour }) => ({ measure, colour, points: measure.points.filter(isIn) }));
  const all = drawn.flatMap(({ points }) => points);
  const isEmpty = all.length === 0;
  const own = isOwn ? series[0]?.measure : undefined;
  const yOf = (point: WearPoint) => (own ? point.value : point.line);
  const [first, end] = [Math.min(...all.map(xOf)), Math.max(...all.map(xOf))];
  // a graph of a day or two would only show what comes and goes
  const span: [number, number] = isEmpty ? [0, 1] : along === 'days' ? [Math.min(first, end - 7), end] : [isAll ? Math.min(first, 0) : 0, end];
  const heights = [...all.map(yOf), ...(own ? (own.clean === null ? [] : [own.clean * 0.8, own.clean * 1.2]) : [-10, 30])];
  const yTicks = ticks(Math.min(...heights), Math.max(...heights), 4);
  const x = scale(span, [LEFT, width - RIGHT]);
  const y = scale([yTicks[0]!, yTicks.at(-1)!], [HEIGHT - BOTTOM, TOP]);
  const xTicks = along === 'days' ? dayTicks(span[0], span[1], Math.max(2, width / 90)) : ticks(span[0], span[1], width / 110).filter((at) => at <= span[1]);
  const clean = own ? own.clean : 0;
  const sinceOf = (date: string) => wear.since.findLast((day) => day.date <= date);
  /** where something was that has a date */
  const when = (date: string) => {
    if (along === 'days') return numberOf(date);
    const day = sinceOf(date);
    return day ? xOf(day) : null;
  };
  const isOnIt = ({ at }: { at: number | null }) => at !== null && at >= span[0] && at <= span[1];
  const lastOne = wear.cleaned.at(-1);
  const isNow = ({ date }: { date: string }) => isAll || !lastOne || date > lastOne;
  const events = [
    ...wear.cleaned.map((date) => ({ date, words: 'cleaned', isKnown: true })),
    ...wear.needed.map((date) => ({ date, words: 'needed cleaning', isKnown: true })),
    ...wear.changes.map((change) => ({ ...change, isKnown: false })),
  ].filter(isNow).map((event) => ({ ...event, at: when(event.date) })).filter(isOnIt).sort((a, b) => a.date.localeCompare(b.date));

  const dates = [...new Set(all.map(({ date }) => date))].sort();
  const xOfDate = (date: string) => xOf(all.find((point) => point.date === date)!);
  const point = ({ clientX, currentTarget }: PointerEvent<SVGSVGElement>) => {
    const to = nearest(dates.map((date) => x(xOfDate(date))), clientX - currentTarget.getBoundingClientRect().left);
    setOver(dates.find((date) => x(xOfDate(date)) === to) ?? null);
  };
  const press = (event: KeyboardEvent) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!step || isEmpty) return;
    event.preventDefault();
    const at = over === null ? dates.length : dates.indexOf(over);
    setOver(dates[Math.max(0, Math.min(dates.length - 1, at + step))]!);
  };
  const overX = over !== null && dates.includes(over) ? x(xOfDate(over)) : null;
  const changes = events.filter(({ isKnown }) => !isKnown);
  return (
    <div className="wear" ref={box}>
      <svg
        height={HEIGHT} role="img" tabIndex={0}
        aria-label={own ? `${own.title}, each day` : `How much worse the ${wear.title.toLowerCase()} rolls than when it was clean. The table below has the numbers`}
        onPointerMove={point} onPointerLeave={() => setOver(null)} onKeyDown={press} onBlur={() => setOver(null)}
      >
        {yTicks.map((at) => (
          <g key={at}>
            <line className="grid" x1={LEFT} x2={width - RIGHT} y1={y(at)} y2={y(at)} />
            <text x={LEFT - 8} y={y(at) + 4} textAnchor="end">{own ? at.toLocaleString() : percent(at).replace('.0', '')}</text>
          </g>
        ))}
        {own && <text x={LEFT - 8} y={TOP - 10} textAnchor="end">{own.unit}</text>}
        {!isEmpty && xTicks.map((at) => (
          <text key={at} x={x(at)} y={HEIGHT - 6} textAnchor={x(at) > width - 40 ? 'end' : x(at) < LEFT + 20 ? 'start' : 'middle'}>
            {along === 'days' ? dayOf(dateOf(at)) : `${at.toLocaleString()} m`}
          </text>
        ))}
        {events.map(({ date, words, isKnown, at }) => (
          <g key={date + words}>
            <line className={names({ event: true, known: isKnown })} x1={x(at!)} x2={x(at!)} y1={isKnown ? TOP - 6 : TOP + 6} y2={HEIGHT - BOTTOM} />
            {isKnown && <text x={x(at!)} y={TOP - 10} textAnchor={x(at!) > width - 60 ? 'end' : x(at!) < LEFT + 40 ? 'start' : 'middle'}>{words}</text>}
          </g>
        ))}
        {clean !== null && !isEmpty && (
          <>
            <line className="clean" x1={LEFT} x2={width - RIGHT} y1={y(clean)} y2={y(clean)} />
            <text x={LEFT + 6} y={y(clean) + 14}>clean{own ? `, ${amount(clean, own.unit)}` : ''}</text>
          </>
        )}
        {isEmpty && <text x={(LEFT + width) / 2} y={HEIGHT / 2} textAnchor="middle">Nothing yet. A day needs 20 flicks, or a minute of rolling for slow movement</text>}
        {drawn.map(({ measure, colour, points }) => {
          const dots = points.map((one) => ({ x: x(xOf(one)), y: y(yOf(one)), cycle: one.cycle, day: numberOf(one.date), date: one.date }));
          return own ? (
            dots.map((dot) => <circle key={dot.date} className="dot" cx={dot.x} cy={dot.y} r={5} fill={colour} />)
          ) : (
            <g key={measure.id}>
              <path className="series" stroke={colour} d={pathOf(dots, (before, one) => before.cycle !== one.cycle || one.day - before.day > 7)} />
              {dots.length > 0 && <circle className="dot" cx={dots.at(-1)!.x} cy={dots.at(-1)!.y} r={5} fill={colour} />}
            </g>
          );
        })}
        {overX !== null && <line className="cross" x1={overX} x2={overX} y1={TOP} y2={HEIGHT - BOTTOM} />}
      </svg>
      {over !== null && overX !== null && (
        <div className="wear-tip" role="status" style={overX < width / 2 ? { left: overX + 12 } : { right: width - overX + 12 }}>
          {dayOf(over)}, {lengthOf(sinceOf(over)?.[isAll ? 'total' : 'rolled'] ?? 0)} rolled
          {drawn.map(({ measure, colour, points }) => {
            const one = points.find(({ date }) => date === over);
            return one && (
              <div key={measure.id}>
                <i className="key-line" style={{ background: colour }} />
                <b>{own ? amount(one.value, own.unit) : percent(one.line)}</b> {own ? `${percent(one.worse)} against clean` : `${measure.title}, ${amount(one.value, measure.unit)} that day`}
              </div>
            );
          })}
        </div>
      )}
      {changes.length > 0 && <p className="note">Also on it, as thin lines: {changes.map(({ date, words }) => `${dayOf(date)}: ${words}`).join(' · ')}</p>}
    </div>
  );
}

/** A typical flick from when it was clean, and one of the last days over it. */
function Flick({ wear, colour }: { wear: Wear; colour: string }) {
  const [box, width] = useWidth();
  const { from, to, clean, now } = wear.flick;
  if (!clean) return null;
  const wide = Math.min(width, 440);
  const x = scale([from, to], [LEFT, wide - RIGHT]);
  const y = scale([0, 100], [HEIGHT - BOTTOM, TOP]);
  const path = (speeds: number[]) => pathOf(speeds.map((speed, i) => ({ x: x(from + i * 10), y: y(speed) })));
  return (
    <div className="wear" ref={box}>
      <h3 className="wear-title">A typical flick</h3>
      <svg height={HEIGHT} role="img" aria-label="The speed of a typical flick, from its start to its end">
        {[0, 50, 100].map((at) => (
          <g key={at}>
            <line className="grid" x1={LEFT} x2={wide - RIGHT} y1={y(at)} y2={y(at)} />
            <text x={LEFT - 8} y={y(at) + 4} textAnchor="end">{at}%</text>
          </g>
        ))}
        {[-100, 0, 100, 200, 300].map((at) => <text key={at} x={x(at)} y={HEIGHT - 6} textAnchor="middle">{at < 0 ? `−${-at}` : at} ms</text>)}
        <path className="series clean" d={path(clean)} />
        {now && <path className="series" stroke={colour} d={path(now)} />}
      </svg>
      <p className="note">
        Its speed in percent of the top. Dashed: the first {wear.cleanDays} days{wear.cleaned.length > 0 ? ' after the cleaning' : ''}.
        {now ? <> <i className="key-line" style={{ background: colour }} />The last days</> : ' One of the last days comes over it once there are more.'}
      </p>
    </div>
  );
}

/** How many of the last days are listed. */
const LISTED = 31;

function Recorded({ now }: { now: Trackball }) {
  const days = now.days.toReversed().slice(0, LISTED);
  const cell = (what: ReactNode, i: number) => <td key={i}>{what}</td>;
  return (
    <Block title="What there is" words={now.days.length === 0 ? 'Nothing yet' : `${now.days.length === 1 ? '1 day' : `${now.days.length} days`} with motion on this computer${now.days.length > LISTED ? `, the last ${LISTED} here` : ''}`}>
      {days.length > 0 && (
        <table className="days">
          <thead>
            <tr><th>Day</th>{now.balls.map(({ ball, title }) => <th key={ball}>{title}</th>)}<th>Clicks</th><th title="Packets that never came. A few are harmless">Lost</th></tr>
          </thead>
          <tbody>
            {days.map((day) => (
              <tr key={day.date}>
                {[
                  dayOf(day.date),
                  ...now.balls.map(({ ball }) => (day[ball].stretches ? `${lengthOf(day[ball].mm)} in ${timeOf(day[ball].ms)}` : '–')),
                  day.clicks, day.lost,
                ].map(cell)}
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Block>
  );
}
