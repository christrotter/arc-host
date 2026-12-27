// A graph, the same for all that's shown over time or against something else. What's on it, and in which words, is for
// those who use it.

import { type KeyboardEvent, type PointerEvent, type ReactNode, useEffect, useRef, useState } from 'react';

import { names } from '../controls.tsx';
import { type Dot, nearest, pathOf, scale } from './graph.ts';

/** The colours that lines can have, one after another. They're picked to be told apart by everybody. */
export const colourOf = (i: number) => `var(--series-${i + 1})`;

const HEIGHT = 240;
const [LEFT, RIGHT, TOP, BOTTOM] = [52, 14, 22, 24];

export interface Axis {
  span: [number, number];
  /** where it has words, given how wide the graph is */
  ticks(width: number): number[];
  words(at: number): string;
}

export interface Point extends Dot {
  /** what it's of, such as a day. Those of other lines with the same key are pointed at together */
  key: string;
  /** The line starts anew here. */
  isCut?: boolean;
}

export interface Line {
  key: string;
  /** without one it's what the others are compared with, and dashed */
  colour?: string;
  points: Point[];
  /** a dot for each point, or for the last one. A line without either is only that */
  dots?: 'all' | 'last';
}

export interface Event {
  at: number;
  words: string;
  /** Its words are on the graph. Without that it's a thin line. */
  isNamed: boolean;
}

interface GraphProps {
  /** for those who can't see it */
  label: string;
  title?: string;
  /** `isCentred`: words at the edges are under their place too, though they go past the graph */
  across: Axis & { isCentred?: boolean };
  up: Axis & { unit?: string };
  lines: Line[];
  events?: Event[];
  /** a line across all of it */
  level?: { at: number; words: string };
  /** what it says instead of lines, if there are none */
  empty?: string;
  /** the most that it's wide */
  most?: number;
  /** about what's pointed at, by its key. Without this nothing can be */
  tip?(key: string): ReactNode;
  /** below it */
  children?: ReactNode;
}

/** How wide an element is, as that changes. */
function useWidth() {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(600);
  useEffect(() => {
    const watch = new ResizeObserver(([entry]) => setWidth(Math.round(entry!.contentRect.width)));
    if (box.current) watch.observe(box.current);
    return () => watch.disconnect();
  }, []);
  return [box, width] as const;
}

export function Graph({ label, title, across, up, lines, events = [], level, empty, most = Infinity, tip, children }: GraphProps) {
  const [box, room] = useWidth();
  const width = Math.min(room, most);
  /** the key that's pointed at */
  const [over, setOver] = useState<string | null>(null);
  const x = scale(across.span, [LEFT, width - RIGHT]);
  const y = scale(up.span, [HEIGHT - BOTTOM, TOP]);
  const isEmpty = lines.every(({ points }) => points.length === 0);
  // from the left to the right, each once
  const stops = [...new Map(lines.flatMap(({ points }) => points).map((point) => [point.key, x(point.x)]))]
    .sort(([key, at], [other, to]) => at - to || key.localeCompare(other));
  const point = ({ clientX, currentTarget }: PointerEvent<SVGSVGElement>) => {
    const to = nearest(stops.map(([, at]) => at), clientX - currentTarget.getBoundingClientRect().left);
    setOver(stops.find(([, at]) => at === to)?.[0] ?? null);
  };
  const press = (event: KeyboardEvent) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!step || isEmpty) return;
    event.preventDefault();
    const at = over === null ? stops.length : stops.findIndex(([key]) => key === over);
    setOver(stops[Math.max(0, Math.min(stops.length - 1, at + step))]![0]);
  };
  const leave = () => setOver(null);
  const overX = stops.find(([key]) => key === over)?.[1] ?? null;
  /** Words at the edge stay on the graph. */
  const anchorOf = (at: number, left: number, right: number) => (at > width - right ? 'end' : at < LEFT + left ? 'start' : 'middle');
  return (
    <div className="graph" ref={box}>
      {title && <h3 className="graph-title">{title}</h3>}
      <svg
        height={HEIGHT} role="img" aria-label={label}
        {...(tip && { tabIndex: 0, onPointerMove: point, onPointerLeave: leave, onKeyDown: press, onBlur: leave })}
      >
        {up.ticks(width).map((at) => (
          <g key={at}>
            <line className="grid" x1={LEFT} x2={width - RIGHT} y1={y(at)} y2={y(at)} />
            <text x={LEFT - 8} y={y(at) + 4} textAnchor="end">{up.words(at)}</text>
          </g>
        ))}
        {up.unit && <text x={LEFT - 8} y={TOP - 10} textAnchor="end">{up.unit}</text>}
        {!isEmpty && across.ticks(width).map((at) => (
          <text key={at} x={x(at)} y={HEIGHT - 6} textAnchor={across.isCentred ? 'middle' : anchorOf(x(at), 20, 40)}>{across.words(at)}</text>
        ))}
        {events.map(({ at, words, isNamed }) => (
          <g key={`${at} ${words}`}>
            <line className={names({ event: true, known: isNamed })} x1={x(at)} x2={x(at)} y1={isNamed ? TOP - 6 : TOP + 6} y2={HEIGHT - BOTTOM} />
            {isNamed && <text x={x(at)} y={TOP - 10} textAnchor={anchorOf(x(at), 40, 60)}>{words}</text>}
          </g>
        ))}
        {level && !isEmpty && (
          <>
            <line className="level" x1={LEFT} x2={width - RIGHT} y1={y(level.at)} y2={y(level.at)} />
            <text x={LEFT + 6} y={y(level.at) + 14}>{level.words}</text>
          </>
        )}
        {isEmpty && <text x={(LEFT + width) / 2} y={HEIGHT / 2} textAnchor="middle">{empty}</text>}
        {lines.map(({ key, colour, points, dots }) => {
          const drawn = points.map((one) => ({ ...one, x: x(one.x), y: y(one.y) }));
          return (
            <g key={key}>
              {dots !== 'all' && <path className={names({ series: true, level: !colour })} stroke={colour} d={pathOf(drawn, (_, now) => !!now.isCut)} />}
              {(dots === 'all' ? drawn : dots ? drawn.slice(-1) : []).map((dot) => <circle key={dot.key} className="dot" cx={dot.x} cy={dot.y} r={5} fill={colour} />)}
            </g>
          );
        })}
        {overX !== null && <line className="cross" x1={overX} x2={overX} y1={TOP} y2={HEIGHT - BOTTOM} />}
      </svg>
      {tip && over !== null && overX !== null && (
        <div className="graph-tip" role="status" style={overX < width / 2 ? { left: overX + 12 } : { right: width - overX + 12 }}>{tip(over)}</div>
      )}
      {children}
    </div>
  );
}
