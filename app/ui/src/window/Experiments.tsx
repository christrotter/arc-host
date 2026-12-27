// What's been found out about the trackballs: how much worse each rolls than when it was clean, and what that's from.

import { type ReactNode, useState } from 'react';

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
  { value: 'distance', title: 'Distance rolled' },
];
const SPANS = [{ value: false, title: 'Since cleaning' }, { value: true, title: 'All' }];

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
    <div className="graph-picks">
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
          <WearGraph {...graph} series={[{ measure: opened, colour: colourOf(at) }]} isOwn />
          {opened.id !== 'slow' && <Flick wear={wear} colour={colourOf(at)} />}
        </Block>
      ) : (
        <Block title="Compared with clean" words={`Up is worse. Each line is the middle of 7 days, and clean is the first ${wear.cleanDays} days${last ? ' after a cleaning' : ''}`}>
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
    ...wear.cleaned.map((date) => ({ date, words: 'cleaned', isNamed: true })),
    ...wear.needed.map((date) => ({ date, words: 'needed cleaning', isNamed: true })),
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
        words: (at) => (own ? at.toLocaleString() : percent(at).replace('.0', '')),
      }}
      lines={drawn.map(({ measure, colour, points }) => ({
        key: measure.id, colour, dots: own ? 'all' : 'last',
        points: points.map((one, i) => {
          const before = points[i - 1];
          return { key: one.date, x: xOf(one), y: yOf(one), isCut: !!before && (before.cycle !== one.cycle || numberOf(one.date) - numberOf(before.date) > 7) };
        }),
      }))}
      events={events}
      level={clean === null ? undefined : { at: clean, words: `clean${own ? `, ${amount(clean, own.unit)}` : ''}` }}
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
      title="A typical flick" label="The speed of a typical flick, from its start to its end" most={440}
      across={{ isCentred: true, span: [from, to], ticks: () => [-100, 0, 100, 200, 300], words: (at) => `${at < 0 ? `−${-at}` : at} ms` }}
      up={{ span: [0, 100], ticks: () => [0, 50, 100], words: (at) => `${at}%` }}
      lines={[{ key: 'clean', points: pointsOf(clean) }, ...(now ? [{ key: 'now', colour, points: pointsOf(now) }] : [])]}
    >
      <p className="note">
        Its speed in percent of the top. Dashed: the first {wear.cleanDays} days{wear.cleaned.length > 0 ? ' after the cleaning' : ''}.
        {now ? <> <i className="key-line" style={{ background: colour }} />The last days</> : ' One of the last days comes over it once there are more.'}
      </p>
    </Graph>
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
