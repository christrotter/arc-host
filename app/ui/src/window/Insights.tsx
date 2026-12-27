// How a keyboard has been over time: its scans, and what happened by then.

import { useEffect, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Segments, names } from '../controls.tsx';
import { hasSeveral, titleOf } from '../store.ts';
import type { Board, ScanMark, Scans } from '../types.ts';
import { Block, Page } from './Page.tsx';
import { MARKS, Timeline, numberOf } from './Timeline.tsx';
import { type Range, type View, kept, rangeOf, summaryOf } from './timeline.ts';

const HOUR = 3600;
const SPANS = [{ title: 'Hour', last: HOUR }, { title: 'Day', last: 24 * HOUR }, { title: 'Week', last: 7 * 24 * HOUR }, { title: 'Month', last: 30 * 24 * HOUR }];
const PICKS = [...SPANS.map(({ title, last }) => ({ value: last, title })), { value: 0, title: 'All' }];
/** How often what goes on with the time is asked for again, in ms. */
const AGAIN = 10_000;
/** The service is asked once the user stops for this long, in ms. Until then what's there is moved. */
const REST = 120;

const nowIs = () => Math.ceil(Date.now() / 1000);

/** What it was once it hasn't changed for a while. */
function useRested<T>(value: T, ms: number): T {
  const [rested, setRested] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setRested(value), ms);
    return () => clearTimeout(timer);
  }, [value, ms]);
  return rested;
}

export function InsightsPage({ board }: { board: Board }) {
  const state = useStore();
  const [view, setView] = useState<View>({ last: 24 * HOUR });
  const [now, setNow] = useState(nowIs);
  const [hidden, setHidden] = useState<Partial<Record<ScanMark['what'], boolean>>>({ layer: true });
  const isPart = 'part' in view;
  useEffect(() => {
    if (isPart) return;
    const timer = setInterval(() => document.hidden || setNow(nowIs()), AGAIN);
    return () => clearInterval(timer);
  }, [isPart]);

  const wanted = useRested(view, REST);
  const part = 'part' in wanted ? wanted.part : 'all' in wanted ? null : [now - wanted.last, now] as const;
  const asked = part && { from: Math.floor(part[0]), to: Math.ceil(part[1]) };
  const scans = useAnswer<Scans>({ do: 'scans', board: board.id, ...asked }, now);
  const marks = useAnswer<{ marks: ScanMark[] }>({ do: 'marks', board: board.id }, `${state.told} ${Math.floor(now / 60)}`)?.marks ?? [];
  if (!scans) return null;
  const { first } = scans;
  const title = hasSeveral(state) ? `Insights, ${titleOf(board, state)}` : 'Insights';
  if (first === null) {
    return (
      <Page title={title} isWhole>
        <Block title="Scans" words="Nothing yet. A keyboard that’s in use says each second how it’s doing, and that’s kept from now on" />
      </Page>
    );
  }
  const range = rangeOf(view, first, now);
  const go = (to: Range) => setView({ part: kept(to, first, now) });
  const isShown = (what: ScanMark['what']) => !hidden[what];
  const numbers = summaryOf(scans.points, range);
  const picks = <Segments label="Time shown" options={PICKS} on={'last' in view ? view.last : 'all' in view ? 0 : null} onPick={(last) => (setNow(nowIs()), setView(last ? { last } : { all: true }))} />;
  return (
    <Page title={title} isWhole isWide more={picks}>
      <Block title="Scans" words="How often the keyboard looks at its keys. More is quicker, and other work takes some of them">
        <Timeline scans={scans} range={range} marks={marks.filter(({ what }) => isShown(what))} onRange={go} onAll={() => setView({ all: true })} />
        <div className="chips graph" role="group" aria-label="Marks on the graphs">
          {MARKS.map(({ what, title: words, colour }) => (
            <Button key={what} isSmall aria-pressed={isShown(what)} className={names({ off: !isShown(what) })} onClick={() => setHidden({ ...hidden, [what]: isShown(what) })}>
              <i className="key-line" style={{ background: colour }} />{words}
            </Button>
          ))}
        </div>
      </Block>
      <Block title="In numbers" words={`The part that’s shown${scans.every > 1 ? `. The line is the middle of ${spanOf(scans.every)}, and the band goes from the least to the most` : ', second by second'}`}>
        {!numbers ? <p className="note">The keyboard wasn’t in use here then</p> : (
          <table className="days">
            <tbody>
              <tr><td>Scans in a second</td><td className="number">{numberOf(numbers.middle)}</td><td>from {numberOf(numbers.least)} to {numberOf(numbers.most)}</td></tr>
              <tr><td>Seconds under {numberOf(scans.floor)}</td><td className="number">{numberOf(numbers.under)}</td><td>of {numberOf(numbers.seconds)}. Those right after it starts are normal</td></tr>
              <tr><td>Longest scan</td><td className="number">{numberOf(numbers.longestMs)} ms</td><td /></tr>
              <tr><td>Storage</td><td className="number">{numberOf(numbers.storageMs)} ms</td><td>in each second, on average</td></tr>
            </tbody>
          </table>
        )}
      </Block>
      <Copies board={board} />
    </Page>
  );
}

const spanOf = (seconds: number) => {
  const [many, one] = seconds < HOUR ? [seconds / 60, 'minute'] : seconds < 24 * HOUR ? [seconds / HOUR, 'hour'] : [seconds / 24 / HOUR, 'day'];
  return many === 1 ? `each ${one}` : `${many} ${one}s`;
};

function Copies({ board }: { board: Board }) {
  const { shell, store } = useHere();
  const save = async () => {
    try {
      const to = await shell.folder('Pick a folder for the scans’ history');
      if (to === null) return;
      const { folder } = await shell.ask<{ folder: string }>({ do: 'exportScans', board: board.id, folder: to });
      await shell.reveal(folder);
    } catch (why) {
      store.tell(why instanceof Error ? why.message : String(why));
    }
  };
  return (
    <Block
      title="Copies" words="Each minute since the first, in a file for each month that a spreadsheet can open. They’re only on this computer"
      more={<Button isSmall onClick={() => void save()}>Export history…</Button>}
    />
  );
}
