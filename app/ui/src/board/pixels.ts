// Shapes as whole art pixels, for a look that's drawn like an old game. A shape is a list of runs in art pixels.

import type { Bounds, Outline, Point } from './outline.ts';

/** [row, from, to, row, from, to, …], from the top down and from left to right */
export type Runs = number[];

/** What counts as touching a pixel's edge. */
const HAIR = 0.02;
/** The lines in a row of pixels that are looked at. */
const LINES = [HAIR, 0.35, 0.65, 1 - HAIR];

/** Every pixel that the shape touches, not only those whose middle is in it, so thin things keep their thickness. */
export function fillRuns(outline: Outline, clip: Bounds): Runs {
  let [top, bottom] = [Infinity, -Infinity];
  for (const ring of outline) {
    for (let i = 1; i < ring.length; i += 2) {
      top = Math.min(top, ring[i]!);
      bottom = Math.max(bottom, ring[i]!);
    }
  }
  const first = Math.max(clip[1], Math.floor(top + HAIR));
  const end = Math.min(clip[3], Math.ceil(bottom - HAIR));
  const runs: Runs = [];
  if (end <= first) return runs;

  // where each line crosses an edge, and which way the edge goes
  const crossings: [x: number, way: number][][] = [];
  for (const ring of outline) {
    let [ax, ay] = [ring[ring.length - 2]!, ring[ring.length - 1]!];
    for (let i = 0; i < ring.length; i += 2) {
      const [bx, by] = [ring[i]!, ring[i + 1]!];
      if (ay !== by) {
        const way = by > ay ? 1 : -1;
        const [low, high] = way > 0 ? [ay, by] : [by, ay];
        const slope = (bx - ax) / (by - ay);
        for (let row = Math.max(first, Math.floor(low)); row < Math.min(end, Math.ceil(high)); row++) {
          for (let line = 0; line < LINES.length; line++) {
            const y = row + LINES[line]!;
            if (y < low || y >= high) continue;
            (crossings[(row - first) * LINES.length + line] ??= []).push([ax + (y - ay) * slope, way]);
          }
        }
      }
      [ax, ay] = [bx, by];
    }
  }
  for (let row = first; row < end; row++) {
    const spans: [from: number, to: number][] = [];
    for (let line = 0; line < LINES.length; line++) {
      let [winding, from] = [0, 0];
      for (const [x, way] of (crossings[(row - first) * LINES.length + line] ?? []).sort((a, b) => a[0] - b[0])) {
        if (winding === 0) from = x;
        winding += way;
        if (winding === 0) spans.push([Math.floor(from + HAIR), Math.ceil(x - HAIR)]);
      }
    }
    addRow(runs, row, spans, clip);
  }
  return runs;
}

/** Spans that overlap become one run. */
function addRow(runs: Runs, row: number, spans: [number, number][], clip: Bounds) {
  spans.sort((a, b) => a[0] - b[0]);
  let open: [number, number] | null = null;
  const close = () => {
    if (!open) return;
    const [from, to] = [Math.max(clip[0], open[0]), Math.min(clip[2], open[1])];
    if (to > from) runs.push(row, from, to);
  };
  for (const [from, to] of spans) {
    if (to <= from) continue;
    if (open && from <= open[1]) {
      open[1] = Math.max(open[1], to);
    } else {
      close();
      open = [from, to];
    }
  }
  close();
}

/** More than any board is wide in art pixels. */
const WIDE = 4096;

function runsOf(cells: number[]): Runs {
  const sorted = [...new Set(cells)].sort((a, b) => a - b);
  const runs: Runs = [];
  for (let i = 0; i < sorted.length; ) {
    let end = i + 1;
    while (end < sorted.length && sorted[end] === sorted[end - 1]! + 1) end++;
    const x = sorted[i]! % WIDE;
    runs.push(Math.floor(sorted[i]! / WIDE), x, x + end - i);
    i = end;
  }
  return runs;
}

/** The outline itself, one art pixel wide, with its corners cut as pixel art does. */
export function strokeRuns(outline: Outline, clip: Bounds): Runs {
  const cells: number[] = [];
  for (const ring of outline) {
    const line: [number, number][] = [];
    let [ax, ay] = [ring[ring.length - 2]!, ring[ring.length - 1]!];
    for (let i = 0; i < ring.length; i += 2) {
      const [bx, by] = [ring[i]!, ring[i + 1]!];
      const steps = Math.max(1, Math.ceil(Math.max(Math.abs(bx - ax), Math.abs(by - ay)) * 2));
      for (let step = 1; step <= steps; step++) {
        const x = Math.floor(ax + ((bx - ax) * step) / steps);
        const y = Math.floor(ay + ((by - ay) * step) / steps);
        const [last, before] = [line[line.length - 1], line[line.length - 2]];
        if (last && last[0] === x && last[1] === y) continue;
        if (before && Math.abs(before[0] - x) === 1 && Math.abs(before[1] - y) === 1) line.pop();
        line.push([x, y]);
      }
      [ax, ay] = [bx, by];
    }
    for (const [x, y] of line) {
      if (x >= clip[0] && x < clip[2] && y >= clip[1] && y < clip[3]) cells.push(y * WIDE + x);
    }
  }
  return runsOf(cells);
}

/** The pixels of a shape that pass a test. */
function filterRuns(runs: Runs, keep: (x: number, y: number) => boolean): Runs {
  const cells: number[] = [];
  for (let i = 0; i < runs.length; i += 3) {
    for (let x = runs[i + 1]!; x < runs[i + 2]!; x++) if (keep(x, runs[i]!)) cells.push(runs[i]! * WIDE + x);
  }
  return runsOf(cells);
}

/** What two shapes have in common. */
export function commonRuns(a: Runs, b: Runs): Runs {
  const inside = new Set<number>();
  for (let i = 0; i < b.length; i += 3) for (let x = b[i + 1]!; x < b[i + 2]!; x++) inside.add(b[i]! * WIDE + x);
  return filterRuns(a, (x, y) => inside.has(y * WIDE + x));
}

/** Diagonal lines over a shape, one art pixel wide. */
export function hatchRuns(runs: Runs, spacing: number): Runs {
  let [left, top, bottom] = [Infinity, Infinity, -Infinity];
  for (let i = 0; i < runs.length; i += 3) {
    left = Math.min(left, runs[i + 1]!);
    top = Math.min(top, runs[i]!);
    bottom = Math.max(bottom, runs[i]! + 1);
  }
  const start = left - (bottom - top);
  return filterRuns(runs, (x, y) => {
    const along = x - (y - top) - start;
    return Math.floor((along + 1) / spacing) !== Math.floor(along / spacing);
  });
}

/** As an SVG path, where runs under each other become one box. */
export function runsPath(runs: Runs): string {
  let path = '';
  const open = new Map<number, { row: number; from: number; to: number; rows: number }>();
  const close = ({ row, from, to, rows }: { row: number; from: number; to: number; rows: number }) => {
    path += `M${from} ${row}h${to - from}v${rows}h${from - to}z`;
  };
  for (let i = 0; i < runs.length; i += 3) {
    const [row, from, to] = [runs[i]!, runs[i + 1]!, runs[i + 2]!];
    const key = from * WIDE + to;
    const above = open.get(key);
    if (above && above.row + above.rows === row) {
      above.rows++;
      continue;
    }
    if (above) close(above);
    open.set(key, { row, from, to, rows: 1 });
  }
  open.forEach(close);
  return path;
}

/** A line of single pixels that goes up and down between two points, two pixels at a time. */
export function zigzagRuns([x0, y0]: Point, [x1, y1]: Point): Runs {
  const steps = Math.max(1, Math.round(Math.hypot(x1 - x0, y1 - y0)));
  // where the line's own up is: beside the way it goes
  const [upX, upY] = [(y1 - y0) / steps, -(x1 - x0) / steps];
  const rows = new Map<number, Set<number>>();
  for (let i = 0; i <= steps; i++) {
    const up = Math.floor(i / 2) % 2;
    const [x, y] = [x0 + ((x1 - x0) * i) / steps + upX * up, y0 + ((y1 - y0) * i) / steps + upY * up].map(Math.floor) as Point;
    rows.set(y, (rows.get(y) ?? new Set()).add(x));
  }
  const runs: number[] = [];
  for (const [y, row] of [...rows].sort((a, b) => a[0] - b[0])) {
    for (const x of [...row].sort((a, b) => a - b)) {
      if (runs.at(-3) === y && runs.at(-1) === x) runs[runs.length - 1] = x + 1;
      else runs.push(y, x, x + 1);
    }
  }
  return runs;
}
