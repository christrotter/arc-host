// What's been found out about the trackballs: how much worse each rolls than when it was clean, and what that's from.

import { useState } from 'react';

import { useAnswer } from '../context.ts';
import { Button, Segments, names } from '../controls.tsx';
import type { BallCare, Board, Measure, Trackball, Wear, WearPoint } from '../types.ts';
import { dayOf, lengthOf, timeOf } from './days.ts';
import { Graph, colourOf } from './Graph.tsx';
import { dateOf, dayTicks, numberOf, ticks } from './graph.ts';
import { Block } from './Page.tsx';

type Along = 'days' | 'distance';

const ALONG: { value: Along; title: string }[] = [
  { value: 'days', title: 'Days' },
  { value: 'distance', title: 'Distance' },
];
const SPANS = [{ value: false, title: 'Since cleaning' }, { value: true, title: 'All' }];

const whole = (worse: number) => percent(Math.round(worse)).replace('.0', '');
const percent = (worse: number) => `${worse > 0 ? '+' : worse < 0 ? '−' : ''}${Math.abs(worse).toFixed(Math.abs(worse) < 10 ? 1 : 0)}%`;
const amount = (value: number, unit: string) => `${value.toLocaleString(undefined, { maximumFractionDigits: value < 100 ? 1 : 0 })}${unit === '%' ? '' : ' '}${unit}`;

export function Experiments({ now, board, done }: { now: Trackball; board: Board; done: number }) {
  const [picked, setPicked] = useState<BallCare['ball']>('right');
  // with neither recorded, there's still what was
  const recorded = now.balls.filter((one) => now.recorded?.[one.ball]);
  const balls = recorded.length > 0 ? recorded : now.balls;
  const { ball, title } = balls.find((one) => one.ball === picked) ?? balls[0]!;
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
    <div className="inline">
      {balls.length > 1 && <Segments label="Trackball" options={balls.map((one) => ({ value: one.ball, title: one.title }))} on={ball} onPick={setPicked} />}
      <Segments label="Along" options={ALONG} on={along} onPick={setAlong} />
      <Segments label="From" options={SPANS} on={isAll} onPick={setAll} />
      {opened && <Button onClick={() => setOpen(null)}>Back</Button>}
    </div>
  );
  const graph = { wear, along, isAll, isIn };
  const its = balls.length > 1 && title;
  return (
    <>
      {pick}
      {opened ? (
        <Block title={opened.title} words={its}>
          <WearGraph {...graph} series={[{ measure: opened, colour: colourOf(at) }]} isOwn />
          {opened.id !== 'slow' && <Flick wear={wear} colour={colourOf(at)} />}
        </Block>
      ) : (
        <Block title="Change from clean" words={its}>
          <WearGraph
            {...graph}
            series={wear.measures.map((measure, i) => ({ measure, colour: colourOf(i) })).filter(({ measure }) => isShown(measure))}
          />
          <div className="chips graph" role="group" aria-label="Lines on the graph">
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
      <Block title="Measures">
        <table className="days">
          <thead>
            <tr><th>Measure</th><th className="number">Days</th><th className="number">Clean</th><th className="number">Now</th><th /></tr>
          </thead>
          <tbody>
            {wear.measures.map((measure) => (
              <tr key={measure.id}>
                <td>{measure.title}</td>
                <td className="number">{measure.days}</td>
                <td className="number">{measure.clean === null ? '–' : amount(measure.clean, measure.unit)}</td>
                <td className={names({ number: true, high: measure.now !== null && measure.now > 20 })}>{measure.state}</td>
                <td className="number"><Button isSmall disabled={measure.id === open} onClick={() => setOpen(measure.id)}>Open</Button></td>
              </tr>
            ))}
          </tbody>
        </table>
      </Block>
      <Recorded now={now} balls={balls} />
    </>
  );
}

interface WearGraphProps {
  wear: Wear;
  along: Along;
  isAll: boolean;
  isIn(point: WearPoint): boolean;
  series: { measure: Measure; colour: string }[];
  /** in the measure's own unit, a dot for each day */
  isOwn?: boolean;
}

function WearGraph({ wear, along, isAll, isIn, series, isOwn }: WearGraphProps) {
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
  const clean = own ? own.clean : 0;
  const sinceOf = (date: string) => wear.since.findLast((day) => day.date <= date);
  /** where something was that has a date */
  const when = (date: string) => {
    if (along === 'days') return numberOf(date);
    const day = sinceOf(date);
    return day ? xOf(day) : null;
  };
  const lastOne = wear.cleaned.at(-1);
  const events = [
    ...wear.cleaned.map((date) => ({ date, words: 'Cleaned', isNamed: true })),
    ...wear.changes.map((change) => ({ ...change, isNamed: false })),
  ].filter(({ date }) => isAll || !lastOne || date > lastOne).flatMap((event) => {
    const at = when(event.date);
    return at !== null && at >= span[0] && at <= span[1] ? [{ ...event, at }] : [];
  }).sort((a, b) => a.date.localeCompare(b.date));
  const changes = events.filter(({ isNamed }) => !isNamed);
  return (
    <Graph
      label={own ? `${own.title}, each day` : `How much worse the ${wear.title.toLowerCase()} rolls than when it was clean. The table below has the numbers`}
      across={{
        span,
        ticks: (width) => (along === 'days' ? dayTicks(span[0], span[1], Math.max(2, width / 90)) : ticks(span[0], span[1], width / 110).filter((at) => at <= span[1])),
        words: (at) => (along === 'days' ? dayOf(dateOf(at)) : `${at.toLocaleString()} m`),
      }}
      up={{
        span: [yTicks[0]!, yTicks.at(-1)!], ticks: () => yTicks, unit: own?.unit,
        words: (at) => (own ? at.toLocaleString() : whole(at)),
      }}
      lines={drawn.map(({ measure, colour, points }) => ({
        key: measure.id, colour, dots: own ? 'all' : 'last',
        points: points.map((one, i) => {
          const before = points[i - 1];
          return { key: one.date, x: xOf(one), y: yOf(one), isCut: !!before && (before.cycle !== one.cycle || numberOf(one.date) - numberOf(before.date) > 7) };
        }),
      }))}
      events={events}
      level={clean === null ? undefined : { at: clean, words: `Clean${own ? `, ${amount(clean, own.unit)}` : ''}` }}
      empty="Nothing yet. A day needs 20 flicks, or a minute of rolling for slow movement"
      tip={(date) => (
        <>
          {dayOf(date)}, {lengthOf(sinceOf(date)?.[isAll ? 'total' : 'rolled'] ?? 0)} rolled
          {drawn.map(({ measure, colour, points }) => {
            const one = points.find((point) => point.date === date);
            return one && (
              <div key={measure.id}>
                <i className="key-line" style={{ background: colour }} />
                <b>{own ? amount(one.value, own.unit) : percent(one.line)}</b> {own ? `${percent(one.worse)} against clean` : `${measure.title}, ${amount(one.value, measure.unit)} that day`}
              </div>
            );
          })}
        </>
      )}
    >
      {changes.length > 0 && <p className="note">Also on it, as thin lines: {changes.map(({ date, words }) => `${dayOf(date)}: ${words}`).join(' · ')}</p>}
    </Graph>
  );
}

/** A typical flick from when it was clean, and one of the last days over it. */
function Flick({ wear, colour }: { wear: Wear; colour: string }) {
  const { from, to, clean, now } = wear.flick;
  if (!clean) return null;
  const pointsOf = (speeds: number[]) => speeds.map((speed, i) => ({ key: String(i), x: from + i * 10, y: speed }));
  return (
    <Graph
      title="Typical flick" label="The speed of a typical flick, from its start to its end" most={440}
      across={{ isCentred: true, span: [from, to], ticks: () => [-100, 0, 100, 200, 300], words: (at) => `${at < 0 ? `−${-at}` : at} ms` }}
      up={{ span: [0, 100], ticks: () => [0, 50, 100], words: (at) => `${at}%` }}
      lines={[{ key: 'clean', points: pointsOf(clean) }, ...(now ? [{ key: 'now', colour, points: pointsOf(now) }] : [])]}
    >
      <p className="note">Dashed: clean.{now && ' Solid: now.'}</p>
    </Graph>
  );
}

/** How many of the last days are listed. */
const LISTED = 31;

function Recorded({ now, balls }: { now: Trackball; balls: BallCare[] }) {
  const days = now.days.toReversed().slice(0, LISTED);
  return (
    <Block title="Recorded days">
      {days.length === 0 ? <p className="note">Nothing yet.</p> : (
        <table className="days">
          <thead>
            <tr><th>Day</th>{balls.map(({ ball, title }) => <th key={ball}>{title}</th>)}<th className="number">Clicks</th><th className="number">Lost packets</th></tr>
          </thead>
          <tbody>
            {days.map((day) => (
              <tr key={day.date}>
                <td>{dayOf(day.date)}</td>
                {balls.map(({ ball }) => <td key={ball}>{day[ball].stretches ? `${lengthOf(day[ball].mm)} in ${timeOf(day[ball].ms)}` : '–'}</td>)}
                <td className="number">{day.clicks}</td>
                <td className="number">{day.lost}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Block>
  );
}
