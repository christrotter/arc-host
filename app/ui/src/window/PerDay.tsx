// What happened on each of the last days, as bars, and how long the keyboard had each app layer in them.

import { useState } from 'react';

import { useAnswer } from '../context.ts';
import type { Board, DayCounts, Days } from '../types.ts';
import { dayOf, lengthOf } from './days.ts';
import { Block } from './Page.tsx';
import { layerWords, numberOf } from './Timeline.tsx';

const DAYS = 14;
/** The highest bar, in points. */
const HIGH = 90;
/** The app layers with the longest time. The rest would be too thin to see. */
const LAYERS = 10;

interface Measure {
  title: string;
  of(day: DayCounts): number | null | undefined;
  words(value: number): string;
}

const measuresOf = (floor: number): Measure[] => [
  { title: 'Saves', of: ({ saves }) => saves, words: numberOf },
  { title: 'Save time', of: ({ saveMs }) => saveMs, words: (ms) => `${numberOf(ms)} ms` },
  { title: `Seconds under ${numberOf(floor)}`, of: ({ under }) => under, words: numberOf },
  { title: 'Time in use', of: ({ used }) => used, words: spent },
  { title: 'Keys pressed', of: ({ keys }) => keys, words: numberOf },
  { title: 'Reconnects', of: ({ reconnects }) => reconnects, words: numberOf },
  { title: 'Errors', of: ({ errors }) => errors, words: numberOf },
  { title: 'WLED dropouts', of: ({ dropouts }) => dropouts, words: numberOf },
  { title: 'Distance rolled', of: ({ mm }) => mm, words: lengthOf },
  { title: 'Mouse clicks', of: ({ clicks }) => clicks, words: numberOf },
];

/** Some time of a day. */
export function spent(seconds: number): string {
  if (seconds < 60) return `${seconds} s`;
  const minutes = Math.floor(seconds / 60);
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

export function PerDay({ board, when }: { board: Board; when: unknown }) {
  const [on, setOn] = useState(0);
  const now = useAnswer<Days>({ do: 'days', board: board.id, days: DAYS }, when);
  if (!now) return null;
  const measures = measuresOf(now.floor);
  const { title, of, words } = measures[on]!;
  const most = Math.max(1, ...now.days.map((day) => of(day) ?? 0));
  const saidOf = (day: DayCounts | undefined) => {
    const value = day && of(day);
    return typeof value === 'number' ? words(value) : 'No data';
  };
  const longest = now.layers[0]?.seconds ?? 1;
  return (
    <div className="side-by-side">
      <Block title="Per day">
        <select className="field-text" aria-label="Per day" value={on} onChange={({ target }) => setOn(Number(target.value))}>
          {measures.map((one, i) => <option key={one.title} value={i}>{one.title}</option>)}
        </select>
        <div className="bars graph" role="img" aria-label={`${title}, each day`}>
          {now.days.map((day) => (
            <div key={day.date} title={`${dayOf(day.date)}: ${saidOf(day)}`}>
              <i style={{ height: ((of(day) ?? 0) / most) * HIGH }} /><span>{Number(day.date.slice(8))}</span>
            </div>
          ))}
        </div>
        <p className="note">Today: {saidOf(now.days.at(-1))}</p>
      </Block>
      <Block title="Time per app layer" words={`${DAYS} days`}>
        {now.layers.length === 0 ? <p className="note">No data yet.</p> : (
          <ul className="shares graph">
            {now.layers.slice(0, LAYERS).map(({ layer, seconds }) => (
              <li key={layer}>
                <span>{layerWords(layer)}</span><span><i style={{ width: `${(seconds / longest) * 100}%` }} /></span><span>{spent(seconds)}</span>
              </li>
            ))}
          </ul>
        )}
      </Block>
    </div>
  );
}
