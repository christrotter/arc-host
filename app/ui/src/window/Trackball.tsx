// The trackballs: when each was cleaned and is due again, and what has been recorded of how they move.

import { useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Check, Segments, names } from '../controls.tsx';
import { sizeOf } from '../logs/read.ts';
import { hasSeveral, titleOf } from '../store.ts';
import type { BallCare, Board, Mark, Trackball } from '../types.ts';
import { alone } from '../words.ts';
import { dayOf, dueOf, lengthOf, many, sinceOf } from './days.ts';
import { Experiments } from './Experiments.tsx';
import { Block, Page, Tabs } from './Page.tsx';

type View = 'Overview' | 'Experiments';

const VIEWS: View[] = ['Overview', 'Experiments'];

export function TrackballPage({ board }: { board: Board }) {
  const state = useStore();
  const { shell, store } = useHere();
  const view = VIEWS.find((one) => one === state.tabs.trackball) ?? 'Overview';
  const [done, setDone] = useState(0);
  const now = useAnswer<Trackball>({ do: 'trackball', board: board.id }, `${state.told} ${state.rolled} ${done} ${state.status?.settings.trackballDays}`);
  const ask: Ask = (request) =>
    shell.ask({ ...request, board: board.id }).then(() => setDone((before) => before + 1), (why: Error) => store.tell(why.message));
  return (
    <Page
      tabs={<Tabs all={VIEWS} on={view} onPick={(tab) => store.openTabOf('trackball', tab)} />} isWhole
      more={hasSeveral(state) && <span className="note">{titleOf(board, state)}</span>}
    >
      {now && (view === 'Overview' ? <Overview now={now} board={board} ask={ask} /> : <Experiments now={now} board={board} done={done} />)}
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
      <div className="side-by-side">
        {now.balls.map((ball) => <Ball key={ball.ball} ball={ball} now={now} ask={ask} />)}
      </div>
      <Reminder days={now.reminder} />
      <Recording now={now} board={board} ask={ask} />
    </>
  );
}

function Ball({ ball, now: { today, marks, recorded }, ask }: { ball: BallCare; now: Trackball; ask: Ask }) {
  /** the day that's being entered */
  const [date, setDate] = useState<string | null>(null);
  /** the one that was entered with the last click, for Undo */
  const [entered, setEntered] = useState<string | null>(null);
  const [isOpen, setOpen] = useState(false);
  const its = marks.filter((mark) => mark.ball === ball.ball);
  const undone = its.find((mark) => mark.date === entered);
  const isDue = ball.dueInDays !== null && ball.dueInDays <= 0;
  const enter = (on: string) => {
    // one that was there already isn't this click's to take back
    const isNew = !its.some((mark) => mark.date === on);
    void ask({ do: 'mark', what: 'cleaned', balls: [ball.ball], date: on }).then(() => (setEntered(isNew ? on : null), setDate(null)));
  };
  const remove = (mark: Mark) => void ask({ do: 'unmark', mark }).then(() => setEntered(null));
  const facts = [recorded?.[ball.ball] && `${lengthOf(ball.mm)} rolled`, dueOf(ball)].filter(Boolean).join(' · ');
  return (
    <Block title={ball.title} words={sinceOf(ball)}>
      <p className={names({ facts: true, overdue: isDue })}>{facts || ' '}</p>
      {date === null ? (
        <div className="inline">
          {undone ? <Button onClick={() => remove(undone)}>Undo</Button> : <Button look={isDue ? 'main-one' : undefined} onClick={() => enter(today)}>Cleaned</Button>}
          <Button onClick={() => setDate(today)}>Other date…</Button>
          <Button isOn={isOpen} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>History</Button>
        </div>
      ) : (
        <div className="inline">
          <input
            type="date" className="field-text date" aria-label="Date cleaned" value={date} max={today}
            onChange={({ target }) => setDate(target.value)}
          />
          <Button look="main-one" disabled={!date || date > today} onClick={() => enter(date)}>Cleaned</Button>
          <Button onClick={() => setDate(null)}>Cancel</Button>
        </div>
      )}
      {isOpen && (
        <ul className="lines past">
          {its.toReversed().map((mark) => (
            <li key={mark.date}><span>{dayOf(mark.date)}</span><span>Cleaned</span><Button isSmall onClick={() => remove(mark)}>Remove</Button></li>
          ))}
          {its.length === 0 && <li className="note">Nothing yet.</li>}
        </ul>
      )}
    </Block>
  );
}

const REMINDERS = [30, 45, 60, 90];

function Reminder({ days }: { days: number | null }) {
  const { store } = useHere();
  const all = [...new Set([...REMINDERS, ...(days ? [days] : [])])].sort((a, b) => a - b);
  const options: { value: number | null; title: string }[] = [
    { value: null, title: 'Off' }, ...all.map((value) => ({ value, title: many(value) })),
  ];
  return (
    <Block title="Reminder Schedule">
      <Segments label="Reminder Schedule" options={options} on={days} onPick={(trackballDays) => store.change({ trackballDays })} />
    </Block>
  );
}

/** A switch for each ball, which is one of the keyboard's settings, and what there is. */
function Recording({ now, board, ask }: PartProps) {
  const { shell, store } = useHere();
  const { page } = useStore();
  const [asks, setAsks] = useState<'export' | 'delete' | null>(null);
  const { bytes, days } = now.recordings;
  const field = page?.editor?.sections[0]?.tabs[0]?.fields.find(({ at }) => at.keyboard === 'recordMotion');
  const none = () => setAsks(null);
  const save = async (recordings: boolean) => {
    try {
      const to = await shell.folder('Pick a folder for the trackballs’ history');
      if (to === null) return;
      const { folder } = await shell.ask<{ folder: string }>({ do: 'exportTrackball', board: board.id, folder: to, recordings });
      none();
      await shell.reveal(folder);
    } catch (why) {
      store.tell(why instanceof Error ? why.message : String(why));
    }
  };
  return (
    <Block title="Record motion">
      <p>Captures distance rolled and mouse button clicks.</p>
      {field && (
        <div className="inline">
          {field.rows.map((row) => (
            <Check
              key={row.title} title={row.title} isOn={row.now === true} disabled={!!field.cannot}
              onSet={(isOn) => store.edit({ do: 'set', at: field.at, path: row.path, now: isOn })}
            />
          ))}
          {field.cannot && <span className="note">{field.cannot}</span>}
        </div>
      )}
      {now.trouble && <p className="bad" role="status">{alone(now.trouble)}</p>}
      <div className="inline">
        <span>{days > 0 ? `${many(days)}, ${sizeOf(bytes)}` : 'No recordings.'}</span>
        {asks === null && (
          <>
            <Button disabled={now.days.length === 0 && now.marks.length === 0} onClick={() => setAsks('export')}>Export…</Button>
            <Button disabled={days === 0} onClick={() => setAsks('delete')}>Delete…</Button>
          </>
        )}
        {asks === 'export' && (
          <>
            <Button onClick={() => void save(false)}>Results only…</Button>
            {days > 0 && <Button onClick={() => void save(true)}>With recordings ({sizeOf(bytes)})…</Button>}
            <Button onClick={none}>Cancel</Button>
          </>
        )}
        {asks === 'delete' && (
          <>
            <Button look="danger" onClick={() => void ask({ do: 'deleteRecordings' }).then(none)}>Delete</Button>
            <Button onClick={none}>Cancel</Button>
            <span className="note">Keeps cleanings and graphs. Can’t be undone.</span>
          </>
        )}
      </div>
    </Block>
  );
}
