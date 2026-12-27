// The trackballs: when each was cleaned and is due again, and what has been recorded of how they move.

import { useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Segments } from '../controls.tsx';
import { sizeOf } from '../logs/read.ts';
import { hasSeveral, keyOf, titleOf } from '../store.ts';
import type { BallCare, Board, Mark, Trackball } from '../types.ts';
import { alone } from '../words.ts';
import { dayOf, dueOf, lengthOf, sinceOf, spanOf } from './days.ts';
import { Experiments } from './Experiments.tsx';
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
      {now && (view === 'overview' ? <Overview now={now} board={board} ask={ask} /> : <Experiments now={now} board={board} done={done} />)}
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
              <p className="note">The cleanings, each day’s results and the graph stay. A later version of Arc Host can’t work those days out again, though.</p>
            </>
          ) : <Button isSmall onClick={() => setSure(true)}>Delete recordings…</Button>)}
        </li>
        <Export now={now} board={board} />
      </ul>
    </Block>
  );
}

/** Copies of what's kept, in a folder that the user picks. */
function Export({ now, board }: Omit<PartProps, 'ask'>) {
  const { shell, store } = useHere();
  const [isAsking, setAsking] = useState(false);
  const { bytes, from } = now.recordings;
  if (now.days.length === 0 && now.marks.length === 0) return null;
  const save = async (recordings: boolean) => {
    try {
      const to = await shell.folder('Pick a folder for the trackballs’ history');
      if (to === null) return;
      const { folder } = await shell.ask<{ folder: string }>({ do: 'exportTrackball', board: board.id, folder: to, recordings });
      setAsking(false);
      await shell.reveal(folder);
    } catch (why) {
      store.tell(why instanceof Error ? why.message : String(why));
    }
  };
  return (
    <li>
      <span className="what">Copies</span>
      <span className="note">Each day’s results and the cleanings, which are only on this computer</span>
      {!isAsking ? <Button isSmall onClick={() => (from ? setAsking(true) : void save(false))}>Export history…</Button> : (
        <>
          <Button isSmall onClick={() => void save(false)}>Only those…</Button>
          <Button isSmall onClick={() => void save(true)}>With the recordings, {sizeOf(bytes)}…</Button>
          <Button isSmall onClick={() => setAsking(false)}>Cancel</Button>
        </>
      )}
    </li>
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
