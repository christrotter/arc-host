// The graphs of a keyboard's scans under each other, drawn by uPlot, all of the same time. Colours and letters are the
// theme's: they're read from the page, as what's drawn on a canvas doesn't follow a style sheet.

import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';

import { Button, names } from '../controls.tsx';
import { WORN } from '../theme/wear.ts';
import type { ScanMark, Scans } from '../types.ts';
import { type Panel, type Range, columnsOf, moved, topOf, zoomed } from './timeline.ts';

const [TALL, LOW] = [210, 120];

/** What marks look like, by what they're of. */
export const MARKS: { what: ScanMark['what']; title: string; one: string; colour: string }[] = [
  { what: 'save', title: 'Saves', one: 'Saved', colour: 'var(--series-3)' },
  { what: 'install', title: 'Flashes', one: 'Flashed', colour: 'var(--series-4)' },
  { what: 'error', title: 'Errors', one: 'Error', colour: 'var(--danger)' },
  { what: 'layer', title: 'App layers', one: 'App layer', colour: 'var(--series-5)' },
];

/** With more of a kind in view than this, their lines would hide the graph, so there are only triangles. */
const CROWD = 60;

const LINE = 'var(--series-1)';
const SYNC = 'scans';
/** How near to a mark a click has to be, in points. */
const NEAR = 6;

const when = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
const whenExactly = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', second: '2-digit' });
const hour = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
const hourExactly = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit', second: '2-digit' });
const day = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });

export const numberOf = (value: number) => value.toLocaleString(undefined, { maximumFractionDigits: value < 100 ? 1 : 0 });

/** The words under the graphs: the day where one starts, and the time otherwise. */
const timesOf = (_: uPlot, at: number[], __: number, ___: number, step: number) =>
  at.map((second, i) => {
    const date = new Date(second * 1000);
    const isNew = i === 0 || day.format(date) !== day.format(new Date(at[i - 1]! * 1000));
    const time = (step < 60 ? hourExactly : hour).format(date);
    return step >= 86_400 ? day.format(date) : isNew ? `${time}\n${day.format(date)}` : time;
  });

const wordsOf = ({ what, words, ms }: ScanMark) => {
  const time = ms ? ` (${ms < 1000 ? `${numberOf(ms)} ms` : `${numberOf(ms / 1000)} s`})` : '';
  const { one } = MARKS.find((mark) => mark.what === what)!;
  if (what === 'save') return `${one}${time}`;
  if (what === 'install') return `${one} ${words}`;
  return what === 'layer' ? `${layerWords(words)}${time}` : `${one}: ${words}`;
};

/** How the log calls having none. */
export const layerWords = (words: string) => (words === 'no app layer' ? 'No app layer' : words);

/** What's drawn now, for the graphs to look at. */
interface Now {
  range: Range;
  marks: ScanMark[];
  scans: Scans;
  tops: number[];
  onRange(range: Range): void;
  onReset(): void;
  onMark(mark: ScanMark): void;
}

/** Colours as a canvas takes them. */
function inkOf(box: HTMLElement) {
  const probe = box.appendChild(document.createElement('i'));
  const seen = new Map<string, string>();
  const colour = (css: string) => {
    if (!seen.has(css)) {
      probe.style.color = css;
      seen.set(css, getComputedStyle(probe).color);
    }
    return seen.get(css)!;
  };
  // each that's needed, as the probe goes
  for (const css of [LINE, UNDER, 'var(--line)', 'var(--secondary)', ...MARKS.map((mark) => mark.colour)]) colour(css);
  const { fontFamily } = getComputedStyle(box);
  probe.style.fontSize = 'var(--small-size)';
  const size = parseFloat(getComputedStyle(probe).fontSize);
  probe.remove();
  return { colour: (css: string) => seen.get(css)!, font: `${size}px ${fontFamily}`, size, family: fontFamily };
}
/** where there were too few scans */
const UNDER = 'color-mix(in srgb, var(--danger) 40%, transparent)';

function makeOne(panel: Panel, k: number, isLast: boolean, width: number, to: HTMLElement, now: { current: Now }, ink: { current: ReturnType<typeof inkOf> }, onOver: (at: number | null) => void) {
  const { colour } = { colour: (css: string) => ink.current.colour(css) };
  const axis: uPlot.Axis = { stroke: () => colour('var(--secondary)'), grid: { stroke: () => colour('var(--line)'), width: 1 }, ticks: { show: false }, font: ink.current.font };
  /** Under the line, a bar for each point with a second of too few scans. */
  const underOn = (u: uPlot) => {
    if (!panel.hasFloor) return;
    const { ctx, bbox: { left, top, width: wide, height } } = u;
    const { scans: { points, every }, range: [from, until] } = now.current;
    ctx.save();
    ctx.fillStyle = colour(UNDER);
    let last = left;
    for (const { at, under } of points) {
      if (!under || at + every < from || at > until) continue;
      // one that goes on from the one before, or they'd add up where they meet
      const start = Math.max(last, u.valToPos(at, 'x', true));
      last = Math.min(left + wide, Math.max(start + 2 * uPlot.pxRatio, u.valToPos(at + every, 'x', true)));
      ctx.fillRect(start, top, last - start, height);
    }
    ctx.restore();
  };
  const marksOn = (u: uPlot) => {
    const { ctx, bbox: { left, top, width: wide, height } } = u;
    const dot = uPlot.pxRatio;
    ctx.save();
    if (panel.hasFloor) {
      const { floor } = now.current.scans;
      const y = u.valToPos(floor, 'y', true);
      ctx.strokeStyle = ctx.fillStyle = colour('var(--secondary)');
      ctx.lineWidth = 1.5 * dot;
      ctx.setLineDash([6 * dot, 4 * dot]);
      ctx.beginPath();
      ctx.moveTo(left, y);
      ctx.lineTo(left + wide, y);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.textAlign = 'left';
      ctx.textBaseline = 'top';
      ctx.font = `${ink.current.size * dot}px ${ink.current.family}`;
      ctx.fillText(`Minimum: ${floor.toLocaleString()}`, left + 6 * dot, y + 4 * dot);
    }
    const [from, until] = now.current.range;
    // errors come last, over the others
    for (const { what, colour: css } of MARKS.toReversed().sort((a, b) => Number(a.what === 'error') - Number(b.what === 'error'))) {
      ctx.strokeStyle = ctx.fillStyle = colour(css);
      ctx.lineWidth = dot;
      const seen = now.current.marks.filter((mark) => mark.what === what && mark.at >= from && mark.at <= until);
      for (const mark of seen) {
        const x = u.valToPos(mark.at, 'x', true);
        if (seen.length <= CROWD) {
          ctx.globalAlpha = 0.55;
          ctx.beginPath();
          ctx.moveTo(x, top);
          ctx.lineTo(x, top + height);
          ctx.stroke();
          ctx.globalAlpha = 1;
        }
        ctx.beginPath();
        ctx.moveTo(x - 4 * dot, top);
        ctx.lineTo(x + 4 * dot, top);
        ctx.lineTo(x, top + 6 * dot);
        ctx.fill();
      }
    }
    ctx.restore();
  };
  const line: uPlot.Series = { stroke: () => colour(LINE), width: 1.5, points: { show: false } };
  const u = new uPlot({
    width, height: (k === 0 ? TALL : LOW) + (isLast ? 14 : 0), legend: { show: false }, padding: [8, 10, 0, 0],
    cursor: { sync: { key: SYNC }, drag: { x: true, y: false, setScale: false }, y: false, points: { size: 8, fill: () => colour(LINE), stroke: () => colour(LINE) } },
    scales: { x: { time: true, range: () => now.current.range }, y: { range: () => [0, now.current.tops[k]! * 1.06] } },
    axes: [
      { ...axis, size: isLast ? 38 : 24, space: 90, values: isLast ? timesOf : (...all) => timesOf(...all).map((words) => words.split('\n')[0]!) },
      { ...axis, size: 50, space: 32, values: (_, at) => at.map((value) => value.toLocaleString()) },
    ],
    series: [{}, line],
    hooks: {
      drawAxes: [underOn],
      draw: [marksOn],
      // the others say the same
      setCursor: k === 0 ? [({ cursor: { idx, left = -1 } }) => onOver(left < 0 ? null : idx ?? null)] : [],
      setSelect: [(one) => {
        const { left, width: wide } = one.select;
        if (wide < 4) return;
        const range: Range = [one.posToVal(left, 'x'), one.posToVal(left + wide, 'x')];
        one.setSelect({ left: 0, top: 0, width: 0, height: 0 }, false);
        now.current.onRange(range);
      }],
    },
  }, [[], []] as uPlot.AlignedData, to);
  u.over.addEventListener('wheel', (event) => {
    const { range, onRange } = now.current;
    const long = range[1] - range[0];
    const isSideways = Math.abs(event.deltaX) > Math.abs(event.deltaY);
    // the page scrolls with it otherwise
    if (!isSideways && !event.metaKey && !event.ctrlKey) return;
    event.preventDefault();
    onRange(isSideways ? moved(range, (event.deltaX / u.over.clientWidth) * long) : zoomed(range, u.posToVal(event.offsetX, 'x'), Math.exp(event.deltaY * 0.002)));
  }, { passive: false });
  u.over.addEventListener('mousedown', (event) => {
    if (!event.shiftKey) return;
    event.stopImmediatePropagation();
    const { range } = now.current;
    const move = ({ clientX }: MouseEvent) => now.current.onRange(moved(range, ((event.clientX - clientX) / u.over.clientWidth) * (range[1] - range[0])));
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', () => window.removeEventListener('mousemove', move), { once: true });
  }, true);
  /** the mark that the mouse is on */
  const markAt = (x: number) => {
    const far = (mark: ScanMark) => Math.abs(u.valToPos(mark.at, 'x') - x);
    const [nearest] = now.current.marks.toSorted((a, b) => far(a) - far(b));
    return nearest && far(nearest) <= NEAR ? nearest : undefined;
  };
  let from = 0;
  u.over.addEventListener('mousedown', ({ offsetX }) => void (from = offsetX));
  u.over.addEventListener('click', ({ offsetX }) => {
    const mark = Math.abs(offsetX - from) < 4 && markAt(offsetX);
    if (mark) now.current.onMark(mark);
  });
  u.over.addEventListener('mousemove', ({ offsetX }) => void (u.over.style.cursor = markAt(offsetX) ? 'pointer' : ''));
  u.over.addEventListener('dblclick', () => now.current.onReset());
  return u;
}

interface TimelineProps {
  /** under each other, from the top */
  panels: Panel[];
  scans: Scans;
  range: Range;
  marks: ScanMark[];
  /** the user has moved or zoomed to this */
  onRange(range: Range): void;
  /** back to what was shown before that */
  onReset(): void;
  /** it was clicked */
  onMark(mark: ScanMark): void;
  /** the user has enough of this one */
  onClose(panel: Panel): void;
}

export function Timeline({ panels, scans, range, marks, onRange, onReset, onMark, onClose }: TimelineProps) {
  const box = useRef<HTMLDivElement>(null);
  const places = useRef<(HTMLDivElement | null)[]>([]);
  const charts = useRef<uPlot[]>([]);
  /** which point is pointed at */
  const [over, setOver] = useState<number | null>(null);
  const data = panels.map(({ of }) => columnsOf(scans, [of]));
  const least = new Map(scans.points.map((point) => [point.at, point]));
  const [from, to] = range;
  const isIn = (at: number) => at >= from && at <= to;
  const tops = panels.map(({ top }, k) => topOf(data[k]![1]!.filter((_, i) => isIn(data[k]![0][i]!)), top));
  const now = useRef<Now>(null!);
  now.current = { range, marks, scans, tops, onRange, onReset, onMark };
  const which = panels.map(({ title }) => title).join();

  // made anew for other graphs, and when another theme is put on, whose letters can be wider
  useEffect(() => {
    const inside = box.current!;
    let width = 0;
    let timer = 0;
    const make = () => {
      const ink = { current: inkOf(inside) };
      for (const chart of charts.current) chart.destroy();
      charts.current = panels.map((panel, k) => makeOne(panel, k, k === panels.length - 1, width, places.current[k]!, now, ink, setOver));
      setOver(null);
      setMade((before) => before + 1);
    };
    const watch = new ResizeObserver(([entry]) => {
      const wide = Math.round(entry!.contentRect.width);
      if (!wide || wide === width) return;
      width = wide;
      // not in here, as it changes what's being watched
      clearTimeout(timer);
      timer = window.setTimeout(make);
    });
    watch.observe(inside);
    const wear = () => void (width && make());
    window.addEventListener(WORN, wear);
    return () => {
      clearTimeout(timer);
      watch.disconnect();
      window.removeEventListener(WORN, wear);
      for (const chart of charts.current) chart.destroy();
      charts.current = [];
    };
  }, [which]);
  const [made, setMade] = useState(0);
  useEffect(() => {
    charts.current.forEach((chart, k) => chart.setData(data[k] as uPlot.AlignedData));
    // `data` follows from `scans`
  }, [scans, from, to, marks, made, which]);

  const press = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const long = to - from;
    const next: Range | undefined = {
      ArrowLeft: moved(range, -long / 10), ArrowRight: moved(range, long / 10), '+': zoomed(range, (from + to) / 2, 0.5), '=': zoomed(range, (from + to) / 2, 0.5), '-': zoomed(range, (from + to) / 2, 2),
    }[event.key];
    if (next) onRange(next);
    else if (event.key === '0') onReset();
    else return;
    event.preventDefault();
  };
  const at = over === null ? undefined : data[0]![0][over];
  const near = at === undefined ? [] : marks.filter((mark) => Math.abs(mark.at - at) < (to - from) / 150);
  return (
    <div className="graph timeline" ref={box} tabIndex={0} role="group" aria-label="Graphs of the scans. The arrow keys move them in time, plus and minus zoom, and 0 resets them. The numbers are below" title="Drag to zoom. Double-click to reset." onKeyDown={press}>
      {panels.map((panel, k) => {
        const { title, unit, hasFloor } = panel;
        const values = data[k]![1]!;
        const value = over === null ? null : values[over];
        const point = hasFloor && at !== undefined ? least.get(at) : undefined;
        const highest = Math.max(0, ...values.filter((one, i) => one !== null && isIn(data[k]![0][i]!)).map(Number));
        return (
          <section key={title} aria-label={title}>
            <header>
              <h3>{title}</h3>
              {k === 0 && (
                <span className="note over" role="status">
                  {at !== undefined && `${(scans.every < 60 ? whenExactly : when).format(new Date(at * 1000))}${near.length > 0 ? ` · ${wordsOf(near.at(-1)!)}${near.length > 1 ? `, and ${near.length - 1} more` : ''}` : ''}`}
                </span>
              )}
              {highest > tops[k]! * 1.06 && <span className="note">Peak: {numberOf(highest)}{unit}</span>}
              <span className="grow" />
              <span className={names({ note: value === null || value === undefined })}>
                {typeof value === 'number' && `${numberOf(value)}${unit}`}
                {point && point.most !== point.least && <span className="note"> ({numberOf(point.least)} to {numberOf(point.most)})</span>}
              </span>
              {k > 0 && <Button isSmall look="plain" aria-label={`Remove ${title}`} title="Remove" onClick={() => onClose(panel)}>✕</Button>}
            </header>
            <div ref={(place) => void (places.current[k] = place)} />
          </section>
        );
      })}
    </div>
  );
}
