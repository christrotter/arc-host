// Where things are on a graph: its scales, and the lines on it.

export interface Dot {
  x: number;
  y: number;
}

/** A date's number of days since 1970. */
export const numberOf = (date: string) => Date.parse(`${date}T00:00:00Z`) / 86_400_000;
export const dateOf = (number: number) => new Date(number * 86_400_000).toISOString().slice(0, 10);

/** Round numbers, about as many as wanted, that go from one that's at most `from` to one that's at least `to`. */
export function ticks(from: number, to: number, wanted: number): number[] {
  const rough = (to - from || 1) / wanted;
  const ten = 10 ** Math.floor(Math.log10(rough));
  const step = ten * ([1, 2, 5].find((some) => some * ten >= rough) ?? 10);
  const first = Math.floor(from / step + 1e-9);
  const last = Math.max(first + 1, Math.ceil(to / step - 1e-9));
  // 3 * 0.1 isn't 0.3 to a computer
  return Array.from({ length: last - first + 1 }, (_, i) => Number(((first + i) * step).toPrecision(12)));
}

/** Days for the axis: at most as many as wanted, the same number of days apart, with the last one. */
export function dayTicks(from: number, to: number, wanted: number): number[] {
  const step = [1, 2, 7, 14, 28, 56, 112, 224].find((some) => (to - from) / some < wanted) ?? 365;
  const count = Math.floor((to - from) / step) + 1;
  return Array.from({ length: count }, (_, i) => to - (count - 1 - i) * step);
}

export const scale = ([from, to]: [number, number], [start, end]: [number, number]) => (at: number) =>
  from === to ? (start + end) / 2 : start + ((at - from) / (to - from)) * (end - start);

/** The path through some dots, which starts anew where `isCut` says so. */
export const pathOf = <T extends Dot>(dots: T[], isCut: (before: T, now: T) => boolean = () => false) =>
  dots.map((dot, i) => `${i === 0 || isCut(dots[i - 1]!, dot) ? 'M' : 'L'}${dot.x.toFixed(1)} ${dot.y.toFixed(1)}`).join('');

/** The one that's nearest, of some in any order. */
export const nearest = (all: number[], to: number): number | null =>
  all.reduce<number | null>((best, one) => (best === null || Math.abs(one - to) < Math.abs(best - to) ? one : best), null);
