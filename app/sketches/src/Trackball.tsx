// The Trackball page as round 5 of the review has it, with made-up days. It's the experiment's page, so its graphs stay.

import { useState } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { dayOf } from '../../ui/src/window/days.ts';
import { Graph, colourOf } from '../../ui/src/window/Graph.tsx';
import { dateOf, dayTicks, numberOf, ticks } from '../../ui/src/window/graph.ts';
import { Box } from './fields.tsx';
import { useHistory } from './history.ts';
import { Saving, TABS } from './Window.tsx';

const TODAY = '2026-12-31';
const BALLS = ['Right trackball', 'Left trackball'];
const ago = (date: string) => numberOf(TODAY) - numberOf(date);
const many = (days: number) => `${days} day${days === 1 ? '' : 's'}`;

/** `ends` is how many percent worse it is by now. */
const MEASURES = [
  { title: 'Deceleration', unit: 'mm/s²', clean: 1363, ends: 21 },
  { title: 'Flick distance', unit: 'mm', clean: 12.4, ends: -16 },
  { title: 'Slow movement', unit: '%', clean: 31, ends: 9 },
  { title: 'Acceleration', unit: 'mm/s²', clean: 2210, ends: -3 },
  { title: 'Glide', unit: 'mm/s²', clean: 840, ends: 66 },
];
type Measure = (typeof MEASURES)[number];
/** The days on the graph: one cleaning a while ago, and what came after it. */
const FIRST = '2026-11-01';
const CLEANED = '2026-12-13';
const DAYS = Array.from({ length: 61 }, (_, i) => dateOf(numberOf(FIRST) + i));
const wobble = (i: number, of: number) => Math.sin(i * 1.7 + of * 2.3) * 0.6 + Math.sin(i * 0.6 + of) * 0.8;
/** up is worse, for each of them */
const worseOf = (date: string, of: number) => {
  const isAfter = date >= CLEANED;
  const part = (numberOf(date) - numberOf(isAfter ? CLEANED : FIRST)) / (isAfter ? 18 : 42);
  return Math.abs(MEASURES[of]!.ends) * (isAfter ? 0.35 : 1) * part ** 1.6 + wobble(numberOf(date), of);
};
const percent = (worse: number) => `${worse > 0 ? '+' : worse < 0 ? '−' : ''}${Math.abs(Math.round(worse))}%`;
const amountOf = (one: Measure, worse: number) => one.clean * (1 + (worse / 100) * Math.sign(one.ends));
const say = (value: number, unit: string) => `${value.toLocaleString('en', { maximumFractionDigits: value < 100 ? 1 : 0 })}${unit === '%' ? '' : ' '}${unit}`;

export function Trackball({ start = 'Overview' }: { start?: string }) {
  const [page, setPage] = useState(start);
  const history = useHistory('Trackball', () => {});
  const { now, change } = history;
  const captured = (now['record'] as string[] | undefined) ?? BALLS;
  return (
    <div className="frame app devices whole">
      <div className="bar"><b>Arc Host</b><span className="state">Connected</span><nav>{TABS.map((one) => <span key={one} className={one === 'Trackball' ? 'on' : ''}>{one}</span>)}</nav></div>
      <header className="strip">
        <div className="which"><Segments isTabs label="Pages" options={['Overview', 'Experiments'].map((one) => ({ value: one, title: one }))} on={page} onPick={setPage} /></div>
        <Saving {...history} />
      </header>
      <main>
        {/* both stay, as what's entered on one is still there after a look at the other */}
        <div className="things" hidden={page !== 'Overview'}>
          <Overview captured={captured} />
          <Recording captured={captured} onCapture={(balls) => change((was) => ({ ...was, record: balls.length === BALLS.length ? undefined : balls }))} />
        </div>
        <div className="things" hidden={page !== 'Experiments'}><Experiments balls={captured.length ? captured : BALLS} /></div>
      </main>
    </div>
  );
}

function Overview({ captured }: { captured: string[] }) {
  const [days, setDays] = useState<number | null>(45);
  const options: { value: number | null; title: string }[] = [{ value: null, title: 'Off' }, ...[30, 45, 60, 90].map((value) => ({ value, title: `${value} days` }))];
  return (
    <>
      <div className="side-by-side">{BALLS.map((one, i) => <Ball key={one} title={one} first={i ? ['2026-11-10'] : [CLEANED, FIRST]} rolled={i ? 24 : 91} isCaptured={captured.includes(one)} reminder={days} />)}</div>
      <Box title="Reminder Schedule"><Segments label="Reminder Schedule" options={options} on={days} onPick={setDays} /></Box>
    </>
  );
}

function Ball({ title, first, rolled, isCaptured, reminder }: { title: string; first: string[]; rolled: number; isCaptured: boolean; reminder: number | null }) {
  const [dates, setDates] = useState(first);
  /** what Undo takes back */
  const [before, setBefore] = useState<string[] | null>(null);
  const [date, setDate] = useState<string | null>(null);
  const [isOpen, setOpen] = useState(false);
  const last = dates[0];
  const due = last && reminder !== null ? reminder - ago(last) : null;
  const clean = (on: string) => (setBefore(dates), setDates([...new Set([on, ...dates])].sort().reverse()), setDate(null));
  const facts = [
    isCaptured && `${last === first[0] ? rolled : 0} m rolled`,
    due !== null && (due > 0 ? `Due in ${many(due)}` : due === 0 ? 'Due today' : `${many(-due)} overdue`),
  ].filter(Boolean).join(' · ');
  return (
    <Box title={title} value={!last ? 'Never cleaned' : ago(last) === 0 ? 'Cleaned today' : `Cleaned ${many(ago(last))} ago`}>
      <p className={names({ facts: true, overdue: due !== null && due <= 0 })}>{facts || ' '}</p>
      {date === null ? (
        <div className="add">
          {before ? <Button onClick={() => (setDates(before), setBefore(null))}>Undo</Button> : <Button look={due !== null && due <= 0 ? 'main-one' : undefined} onClick={() => clean(TODAY)}>Cleaned</Button>}
          <Button onClick={() => setDate(TODAY)}>Other date…</Button>
          <Button isOn={isOpen} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>History</Button>
        </div>
      ) : (
        <div className="add">
          <input type="date" className="field-text date" aria-label="Date cleaned" value={date} max={TODAY} onChange={({ target }) => setDate(target.value)} />
          <Button look="main-one" disabled={!date || date > TODAY} onClick={() => clean(date)}>Cleaned</Button>
          <Button onClick={() => setDate(null)}>Cancel</Button>
        </div>
      )}
      {isOpen && (
        <ul className="lines past">
          {dates.map((one) => <li key={one}><span>{dayOf(one)}</span><span>Cleaned</span><Button isSmall onClick={() => (setBefore(null), setDates(dates.filter((it) => it !== one)))}>Remove</Button></li>)}
          {!dates.length && <li className="note">Nothing yet.</li>}
        </ul>
      )}
    </Box>
  );
}

/** A switch for each ball. With both off, the keyboard doesn't send its motion either, so it's saved like its other settings. */
function Recording({ captured, onCapture }: { captured: string[]; onCapture(balls: string[]): void }) {
  const [asks, setAsks] = useState<'export' | 'delete' | null>(null);
  const [isThere, setThere] = useState(true);
  return (
    <Box title="Record motion">
      <p>Captures distance rolled and mouse button clicks.</p>
      <div className="inline">
        {BALLS.map((one) => {
          const isOn = captured.includes(one);
          return (
            <label key={one} className="check">
              <input type="checkbox" checked={isOn} onChange={() => onCapture(BALLS.filter((it) => (it === one ? !isOn : captured.includes(it))))} /> {one}
            </label>
          );
        })}
      </div>
      <div className="inline kept">
        <span>{isThere ? '52 days, 8.4 MB' : 'No recordings.'}</span>
        {asks === null && <><Button onClick={() => setAsks('export')}>Export…</Button><Button disabled={!isThere} onClick={() => setAsks('delete')}>Delete…</Button></>}
        {asks === 'export' && <><Button onClick={() => setAsks(null)}>Results only…</Button>{isThere && <Button onClick={() => setAsks(null)}>With recordings (8.4 MB)…</Button>}<Button onClick={() => setAsks(null)}>Cancel</Button></>}
        {asks === 'delete' && <><Button look="danger" onClick={() => (setThere(false), setAsks(null))}>Delete</Button><Button onClick={() => setAsks(null)}>Cancel</Button><span className="note">Keeps cleanings and graphs. Can’t be undone.</span></>}
      </div>
    </Box>
  );
}

function Experiments({ balls }: { balls: string[] }) {
  const [picked, setPicked] = useState(balls[0]!);
  const ball = balls.includes(picked) ? picked : balls[0]!;
  const [along, setAlong] = useState('Days');
  const [isAll, setAll] = useState(true);
  const [open, setOpen] = useState<number | null>(null);
  const [hidden, setHidden] = useState(['Glide']);
  const own = open === null ? undefined : MEASURES[open];
  const days = DAYS.filter((date) => isAll || date > CLEANED);
  const xOf = (date: string) => (along === 'Days' ? numberOf(date) : (numberOf(date) - numberOf(days[0]!)) * 5);
  const span: [number, number] = [xOf(days[0]!), xOf(days.at(-1)!)];
  const yOf = (date: string, of: number) => (own ? amountOf(own, worseOf(date, of)) : worseOf(date, of));
  const shown = MEASURES.map((one, of) => ({ one, of })).filter(({ one, of }) => (own ? of === open : !hidden.includes(one.title)));
  const all = shown.flatMap(({ of }) => days.map((date) => yOf(date, of)));
  const yTicks = own ? ticks(Math.min(...all, own.clean * 0.8), Math.max(...all, own.clean * 1.2), 4) : ticks(Math.min(-10, ...all), Math.max(30, ...all), 4);
  return (
    <>
      <div className="add">
        {balls.length > 1 && <Segments label="Trackball" options={balls.map((value) => ({ value, title: value }))} on={ball} onPick={setPicked} />}
        <Segments label="Along" options={['Days', 'Distance'].map((value) => ({ value, title: value }))} on={along} onPick={setAlong} />
        <Segments label="From" options={[{ value: false, title: 'Since cleaning' }, { value: true, title: 'All' }]} on={isAll} onPick={setAll} />
        {own && <Button onClick={() => setOpen(null)}>Back</Button>}
      </div>
      <Box title={own?.title ?? 'Change from clean'} value={balls.length > 1 ? ball : ''}>
        <Graph
          label={own ? `${own.title}, each day` : 'Change from clean'}
          across={{ span, ticks: (width) => (along === 'Days' ? dayTicks(span[0], span[1], Math.max(2, width / 90)) : ticks(span[0], span[1], width / 110).filter((at) => at <= span[1])), words: (at) => (along === 'Days' ? dayOf(dateOf(at)) : `${at} m`) }}
          up={{ span: [yTicks[0]!, yTicks.at(-1)!], ticks: () => yTicks, words: (at) => (own ? at.toLocaleString('en') : percent(at)), ...(own && { unit: own.unit }) }}
          lines={shown.map(({ one, of }) => ({ key: one.title, colour: colourOf(of), dots: own ? 'all' as const : 'last' as const, points: days.map((date) => ({ key: date, x: xOf(date), y: yOf(date, of), isCut: date === CLEANED })) }))}
          events={isAll ? [{ at: xOf(CLEANED), words: 'Cleaned', isNamed: true }] : []}
          level={{ at: own ? own.clean : 0, words: own ? `Clean, ${say(own.clean, own.unit)}` : 'Clean' }}
          tip={(date) => <>{dayOf(date)}{shown.map(({ one, of }) => <div key={one.title}><i className="key-line" style={{ background: colourOf(of) }} /><b>{percent(worseOf(date, of))}</b> {one.title}, {say(amountOf(one, worseOf(date, of)), one.unit)}</div>)}</>}
        />
        {!own && (
          <div className="chips graph" role="group" aria-label="Lines on the graph">
            {MEASURES.map(({ title }, i) => {
              const isShown = !hidden.includes(title);
              return <Button key={title} isSmall aria-pressed={isShown} className={names({ off: !isShown })} onClick={() => setHidden(isShown ? [...hidden, title] : hidden.filter((one) => one !== title))}><i className="key-line" style={{ background: colourOf(i) }} />{title}</Button>;
            })}
          </div>
        )}
        {own && own.title !== 'Slow movement' && <Flick colour={colourOf(open!)} />}
      </Box>
      <Box title="Measures">
        <table className="days">
          <thead><tr><th>Measure</th><th className="number">Days</th><th className="number">Clean</th><th className="number">Now</th><th /></tr></thead>
          <tbody>
            {MEASURES.map((one, i) => {
              const worse = worseOf(TODAY, i);
              return (
                <tr key={one.title}>
                  <td>{one.title}</td><td className="number">{DAYS.length}</td><td className="number">{say(one.clean, one.unit)}</td>
                  <td className={names({ number: true, high: worse > 20 })}>{percent(worse)}</td>
                  <td className="number"><Button isSmall disabled={open === i} onClick={() => setOpen(i)}>Open</Button></td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </Box>
      <Box title="Recorded days">
        <table className="days">
          <thead><tr><th>Day</th>{balls.map((one) => <th key={one}>{one}</th>)}<th className="number">Clicks</th><th className="number">Lost packets</th></tr></thead>
          <tbody>
            {DAYS.slice(-31).reverse().map((date, i) => (
              <tr key={date}><td>{dayOf(date)}</td>{balls.map((one, of) => <td key={one}>{(5 + wobble(i, of)).toFixed(1)} m in {Math.round(140 + 30 * wobble(i, of))} s</td>)}<td className="number">{Math.round(620 + 90 * wobble(i, 3))}</td><td className="number">{i % 9 === 4 ? 1 : 0}</td></tr>
            ))}
          </tbody>
        </table>
      </Box>
    </>
  );
}

function Flick({ colour }: { colour: string }) {
  const shape = (falls: number) => Array.from({ length: 41 }, (_, i) => {
    const at = -100 + i * 10;
    return { key: String(i), x: at, y: 100 * Math.exp(-((at / (at < 0 ? 42 : falls)) ** 2)) };
  });
  return (
    <Graph
      title="Typical flick" label="Typical flick" most={440}
      across={{ isCentred: true, span: [-100, 300], ticks: () => [-100, 0, 100, 200, 300], words: (at) => `${at < 0 ? `−${-at}` : at} ms` }}
      up={{ span: [0, 100], ticks: () => [0, 50, 100], words: (at) => `${at}%` }}
      lines={[{ key: 'clean', points: shape(110) }, { key: 'now', colour, points: shape(92) }]}
    >
      <p className="note">Dashed: clean. Solid: now.</p>
    </Graph>
  );
}
