// The trackballs: when each was cleaned and is due again, and what has been recorded of how they move.

import { type ReactNode, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Segments } from '../controls.tsx';
import { sizeOf } from '../logs/read.ts';
import { hasSeveral, keyOf, titleOf } from '../store.ts';
import type { BallCare, Board, Mark, Trackball } from '../types.ts';
import { alone } from '../words.ts';
import { dayOf, dueOf, lengthOf, sinceOf, spanOf, timeOf } from './days.ts';
import { Block, Page, State } from './Page.tsx';

type View = 'overview' | 'experiments';

const VIEWS: { value: View; title: string }[] = [
  { value: 'overview', title: 'Overview' },
  { value: 'experiments', title: 'Experiments' },
];

export function TrackballPage({ board }: { board: Board }) {
  const state = useStore();
  const { shell, store } = useHere();
  const [view, setView] = useState<View>('overview');
  const [done, setDone] = useState(0);
  const now = useAnswer<Trackball>({ do: 'trackball', board: board.id }, `${state.told} ${state.rolled} ${done} ${state.status?.settings.trackballDays}`);
  const ask: Ask = (request) =>
    shell.ask({ ...request, board: board.id }).then(() => setDone((before) => before + 1), (why: Error) => store.tell(why.message));
  return (
    <Page
      title={hasSeveral(state) ? `Trackball, ${titleOf(board, state)}` : 'Trackball'} isWhole
      more={<Segments isTabs label="Trackball" options={VIEWS} on={view} onPick={setView} />}
    >
      {now && (view === 'overview' ? <Overview now={now} board={board} ask={ask} /> : <Experiments now={now} />)}
    </Page>
  );
}

type Ask = (request: { do: string } & Record<string, unknown>) => Promise<void>;

interface PartProps {
  now: Trackball;
  board: Board;
  ask: Ask;
}

function Overview({ now, board, ask }: PartProps) {
  return (
    <>
      <Block title="Since the last cleaning" words="A bearing with dirt in it makes the ball harder to move, so slowly that it’s hard to notice">
        <ul className="rows">
          {now.balls.map((ball) => <Since key={ball.ball} ball={ball} today={now.today} ask={ask} />)}
        </ul>
      </Block>
      <Reminder days={now.reminder} />
      <Recording now={now} board={board} ask={ask} />
      <History now={now} ask={ask} />
    </>
  );
}

function Since({ ball, today, ask }: { ball: BallCare; today: string; ask: Ask }) {
  /** the day that's being entered */
  const [date, setDate] = useState<string | null>(null);
  const { title, dueInDays } = ball;
  const mark = (what: Mark['what'], on: string) => ask({ do: 'mark', what, balls: [ball.ball], date: on });
  const isDue = dueInDays !== null && dueInDays <= 0;
  return (
    <li>
      <span className="what">{title}</span>
      <State words={sinceOf(ball)} kind={isDue ? 'warn' : ''} />
      {date === null ? (
        <>
          <Button isSmall look={isDue ? 'main-one' : undefined} onClick={() => setDate(today)}>I cleaned it…</Button>
          <Button isSmall title="For when you notice it. It helps to find out what the recordings look like by then" onClick={() => void mark('needed', today)}>
            It needs cleaning
          </Button>
        </>
      ) : (
        <>
          <input
            type="date" className="field-text date" aria-label={`When the ${title.toLowerCase()} was cleaned`} value={date} max={today}
            onChange={({ target }) => setDate(target.value)}
          />
          <Button
            isSmall look="main-one" disabled={!date || date > today}
            onClick={() => void mark('cleaned', date).then(() => setDate(null))}
          >
            Cleaned that day
          </Button>
          <Button isSmall onClick={() => setDate(null)}>Cancel</Button>
        </>
      )}
      <p className="note">
        {ball.cleaned ? `${lengthOf(ball.mm)} rolled since then` : `${lengthOf(ball.mm)} rolled so far`}{dueOf(ball)}
        {ball.neededOn && `. You said on ${dayOf(ball.neededOn)} that it needs cleaning`}
      </p>
    </li>
  );
}

const REMINDERS = [30, 45, 60, 90];

function Reminder({ days }: { days: number | null }) {
  const { store } = useHere();
  const all = [...new Set([...REMINDERS, ...(days ? [days] : [])])].sort((a, b) => a - b);
  const options: { value: number | null; title: string }[] = [
    { value: null, title: 'Off' }, ...all.map((value) => ({ value, title: `${value} days` })),
  ];
  return (
    <Block
      title="Reminder" words="Counts from the last cleaning. It’s at the top of this window and in the menu bar once one is due"
      more={<Segments label="Reminder" options={options} on={days} onPick={(trackballDays) => store.change({ trackballDays })} />}
    />
  );
}

/** Whether it records now, and what there is. */
function Recording({ now, board, ask }: PartProps) {
  const { store } = useHere();
  const [isSure, setSure] = useState(false);
  const { bytes, days, from, to } = now.recordings;
  return (
    <Block title="Recording" words="How far the balls roll, and when a mouse button is pressed. No place on the screen, no app and no key, and it stays on this computer">
      <ul className="rows">
        <li>
          <span className="what">Now</span>
          <State words={now.words} kind={now.records === 'on' ? 'ready' : ''} />
          {(now.records === 'on' || now.records === 'off') && (
            <Button isSmall onClick={() => store.showDevice(keyOf(board))}>{now.records === 'on' ? 'Its setting…' : 'Turn it on…'}</Button>
          )}
          {now.records === 'off' && <p className="note">It’s a setting of the keyboard, “Record trackball motion”, so it’s saved like the others there.</p>}
          {now.trouble && <p className="bad" role="status">{alone(now.trouble)}</p>}
        </li>
        <li>
          <span className="what">On this computer</span>
          <span className="note">{from && to ? `${days === 1 ? '1 day' : `${days} days`}, ${spanOf(from, to)}, ${sizeOf(bytes)}` : 'Nothing yet'}</span>
          {from && (isSure ? (
            <>
              <Button isSmall look="danger" onClick={() => void ask({ do: 'deleteRecordings' }).then(() => setSure(false))}>Delete them</Button>
              <Button isSmall onClick={() => setSure(false)}>Keep them</Button>
              <p className="note">The graph that’s to come needs them. The cleanings and each day’s distance stay either way.</p>
            </>
          ) : <Button isSmall onClick={() => setSure(true)}>Delete recordings…</Button>)}
        </li>
      </ul>
    </Block>
  );
}

function History({ now, ask }: Omit<PartProps, 'board'>) {
  const titleFor = (mark: Mark) => now.balls.find(({ ball }) => ball === mark.ball)?.title ?? mark.ball;
  if (now.marks.length === 0) return null;
  return (
    <Block title="What you’ve entered">
      <ul className="rows">
        {now.marks.toReversed().map((mark) => (
          <li key={JSON.stringify(mark)}>
            <span className="what">{dayOf(mark.date)}</span>
            <span className="note">{titleFor(mark)} {mark.what === 'cleaned' ? 'cleaned' : 'needed cleaning'}</span>
            <Button isSmall onClick={() => void ask({ do: 'unmark', mark })}>Remove</Button>
          </li>
        ))}
      </ul>
    </Block>
  );
}

/** How many of the last days are listed. */
const LISTED = 31;

/** What there is to find out more from. The graph comes with a later version. */
function Experiments({ now }: { now: Trackball }) {
  const days = now.days.toReversed().slice(0, LISTED);
  const cell = (what: ReactNode, i: number) => <td key={i}>{what}</td>;
  return (
    <>
      <Block title="The graph" words="Comes in a later version, with flick distance, slow movement, speeding up and slowing down" >
        <p className="note">
          It’s worked out from the recordings, so it’ll cover every day that’s recorded from now on. The first cleaning after that is what it
          gets tested against.
        </p>
      </Block>
      <Block title="What there is" words={now.days.length === 0 ? 'Nothing yet' : `${now.days.length === 1 ? '1 day' : `${now.days.length} days`} with motion${now.days.length > LISTED ? `, the last ${LISTED} here` : ''}`}>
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
    </>
  );
}
