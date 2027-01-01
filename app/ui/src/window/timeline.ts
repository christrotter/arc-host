// What the graphs of the Metrics page draw and how they're moved in time, without the drawing.

import type { Scans, ScansPoint } from '../types.ts';

export interface Panel {
  title: string;
  unit: string;
  of(point: ScansPoint): number | null;
  /** the least that it goes up to */
  top: number;
  /** it has a line for the least that it should be */
  hasFloor?: boolean;
}

/** How much of something there was in each second. */
const each = (of: (point: ScansPoint) => number | undefined) => (point: ScansPoint) => {
  const all = of(point);
  return all === undefined ? null : all / point.seconds;
};

export const SCAN_RATE: Panel = { title: 'Scan rate', unit: '', top: 1200, hasFloor: true, of: ({ middle }) => middle };

/** The other graphs, which the user can add. */
export const DETAILS: { title: string; panels: Panel[] }[] = [
  {
    title: 'Time',
    panels: [
      { title: 'Longest scan', unit: ' ms', top: 1, of: ({ longestUs }) => longestUs / 1000 },
      { title: 'Flash time', unit: ' ms/s', top: 1, of: each(({ storageMs }) => storageMs) },
      { title: 'Longest flash operation', unit: ' ms', top: 1, of: ({ storageRunMs }) => storageRunMs ?? null },
      { title: 'Idle time', unit: ' ms/s', top: 1, of: each(({ idleMs }) => idleMs) },
    ],
  },
  {
    title: 'Flash',
    panels: [
      { title: 'Pages written', unit: '/s', top: 1, of: each(({ pages }) => pages) },
      { title: 'Sectors erased', unit: '/s', top: 1, of: each(({ erases }) => erases) },
      { title: 'Reads', unit: '/s', top: 1, of: each(({ reads }) => reads) },
      { title: 'Data read', unit: ' KB/s', top: 1, of: each(({ readKb }) => readKb) },
      { title: 'Cache hits', unit: '%', top: 100, of: ({ cacheHits }) => cacheHits ?? null },
    ],
  },
  {
    title: 'Communication',
    panels: [
      { title: 'Raw HID packets', unit: '/s', top: 1, of: each(({ hostPackets }) => hostPackets) },
      { title: 'Split transactions', unit: '/s', top: 1, of: each(({ splitRpcs }) => splitRpcs) },
    ],
  },
];

/** From when to when, in seconds since 1970. */
export type Range = [from: number, to: number];

/** What's in view: the last so many seconds, which goes on with the time, all there is, or a part that the user picked. */
export type View = { last: number } | { all: true } | { part: Range };

/** Nobody looks at less than this many seconds. */
export const LEAST = 60;
/** Seconds without a word before a line is cut. The keyboard says something each second, and one can get lost. */
const GAP = 5;

export function rangeOf(view: View, first: number, now: number): Range {
  if ('part' in view) return view.part;
  return ['all' in view ? Math.min(first, now - LEAST) : Math.max(Math.min(first, now - LEAST), now - view.last), now];
}

/** A range that was moved or zoomed, kept to where there's something. */
export function kept([from, to]: Range, first: number, now: number): Range {
  const most = Math.max(LEAST, now - first);
  const long = Math.min(most, Math.max(LEAST, to - from));
  const start = Math.max(now - most, Math.min(now - long, (from + to - long) / 2));
  return [start, start + long];
}

/** Around a moment, which stays where it is. */
export const zoomed = ([from, to]: Range, at: number, by: number): Range => [at - (at - from) * by, at + (to - at) * by];

export const moved = ([from, to]: Range, by: number): Range => [from + by, to + by];

/** The times, then a list for each of what's asked, with nulls where the line is cut. */
export function columnsOf({ every, points }: Pick<Scans, 'every' | 'points'>, wanted: ((point: ScansPoint) => number | null)[]): [number[], ...(number | null)[][]] {
  const times: number[] = [];
  const all: (number | null)[][] = wanted.map(() => []);
  points.forEach((point, i) => {
    const before = points[i - 1];
    if (before && point.at - before.at > Math.max(GAP, every)) {
      times.push(before.at + every);
      for (const list of all) list.push(null);
    }
    times.push(point.at);
    wanted.forEach((of, k) => all[k]!.push(of(point)));
  });
  return [times, ...all];
}

/** How high a graph goes. A few values that are far over the rest would press those flat, so they go off its top. */
export function topOf(values: (number | null)[], least: number): number {
  const sorted = values.filter((value) => value !== null).sort((a, b) => a - b);
  const most = sorted.at(-1) ?? 0;
  const usual = sorted[Math.floor((sorted.length - 1) * 0.985)] ?? 0;
  return Math.max(least, most > usual * 1.6 && usual > 0 ? usual * 1.3 : most);
}

/** What's in view, in numbers. */
export function summaryOf(points: ScansPoint[], [from, to]: Range) {
  const all = points.filter(({ at }) => at >= from && at <= to);
  if (all.length === 0) return null;
  const sum = (of: (point: ScansPoint) => number) => all.reduce((before, point) => before + of(point), 0);
  const middles = all.map(({ middle }) => middle).sort((a, b) => a - b);
  const seconds = sum((point) => point.seconds);
  return {
    seconds,
    under: sum((point) => point.under),
    least: Math.min(...all.map(({ least }) => least)),
    middle: middles[Math.floor(middles.length / 2)]!,
    most: Math.max(...all.map(({ most }) => most)),
    longestMs: Math.max(...all.map(({ longestUs }) => longestUs)) / 1000,
    storageMs: sum((point) => point.storageMs) / seconds,
  };
}
