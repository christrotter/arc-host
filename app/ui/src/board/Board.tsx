// A board with a layer on it. It draws the shapes that `geometry.ts` makes and what the core says that they show.

import {
  type KeyboardEvent, type PointerEvent, memo, useEffect, useId, useLayoutEffect, useMemo, useRef, useState,
} from 'react';

import { names } from '../controls.tsx';
import type { TrimShape } from '../theme/format.ts';
import { inkOnHex } from '../theme/wear.ts';
import type { Ball, Led, Look, Open, Part } from '../types.ts';
import { inOrder, isWay, nearest } from './focus.ts';
import type { BallShapes, Geometry, PartShapes, TextPlace } from './geometry.ts';
import { type Font } from './measure.ts';
import { fit } from './legend.ts';
import { type Moves, STRIPE, colourAt, phaseAt } from './moves.ts';

interface Props {
  title: string;
  shapes: Geometry;
  look: Look;
  font: Font;
  open: Open | null;
  /** the leds of an encoder that are on show: while it's still, turned ⟲ or turned ⟳ */
  turn: number;
  /** what the board has around it: another one, and it may be somewhere else */
  room: object;
  /** what the theme draws on the case */
  trim?: TrimShape[];
  onOpen(open: Open): void;
  /** where what's open is in the window */
  onAnchor(anchor: DOMRect): void;
}

export function Board({ title, shapes, look, font, open, turn, room, trim, onOpen, onAnchor }: Props) {
  const svg = useRef<SVGSVGElement>(null);
  const [pointed, setPointed] = useState<string | null>(null);
  const [focused, setFocused] = useState<string | null>(null);
  const order = useMemo(() => inOrder(shapes.parts), [shapes]);
  const id = useId().replace(/[^\w-]/g, '');
  const stripes = useStripes(look);
  useMoves(svg, shapes, look, stripes, turn);

  const nameAt = (target: EventTarget | null) =>
    (target as Element | null)?.closest?.('[data-part]')?.getAttribute('data-part') ?? null;
  const openPart = (name: string) => onOpen(name === 'left' || name === 'right' ? { ball: name } : { part: name });
  const goTo = (name: string) => {
    setFocused(name);
    svg.current?.querySelector<SVGGElement>(`[data-part="${name}"]`)?.focus();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const name = nameAt(event.target);
    if (!name || event.metaKey || event.ctrlKey || event.altKey) return;
    const at = order.findIndex((part) => part.name === name);
    if (event.key === 'Enter' || event.key === ' ') {
      openPart(name);
    } else if (event.key === 'Tab') {
      // past the ends, Tab goes on to what's next to the board
      const next = order[at + (event.shiftKey ? -1 : 1)];
      if (at < 0 || !next) return;
      goTo(next.name);
    } else if (isWay(event.key)) {
      const next = at >= 0 && nearest(shapes.parts, order[at]!, event.key);
      if (next) goTo(next.name);
    } else {
      return;
    }
    event.preventDefault();
  };
  const said = pointed ?? focused;
  const about: Ball | Part | null = said === 'left' ? look.balls[0] : said === 'right' ? look.balls[1] : said ? (look.parts[said] ?? null) : null;
  const openName = open === null || open === 'layer' ? null : 'part' in open ? open.part : open.ball;
  useLayoutEffect(() => {
    const own = shapes.parts.find((part) => part.name === openName) ?? shapes.balls.find((ball) => ball.side === openName);
    if (!own || !svg.current) return;
    svg.current.querySelector(`[data-part="${openName}"]`)?.scrollIntoView({ block: 'nearest' });
    const box = svg.current.getBoundingClientRect();
    const [left, top, right, bottom] = own.anchor.map((n) => n * shapes.unit) as [number, number, number, number];
    onAnchor(new DOMRect(box.left + left, box.top + top, right - left, bottom - top));
  }, [openName, shapes, room, onAnchor]);
  /** the one that Tab comes to first */
  const first = focused && order.some((part) => part.name === focused) ? focused : order[0]?.name;

  return (
    <div
      className={names({ board: true, pixels: shapes.isPixels, smooth: !shapes.isPixels })}
      style={{ width: shapes.width * shapes.unit, height: shapes.height * shapes.unit }}
    >
      <div
        className="board-bar"
        style={{ height: shapes.bar * shapes.unit, borderBottomWidth: shapes.unit, fontSize: `min(var(--small-size), ${shapes.bar * shapes.unit * 0.85}px)` }}
      >
        <span className="board-title">{title}  ·  {look.title}</span>
        {about && (
          <span className="board-words">
            <b>{about.title}</b> {about.words}
            {about.isEdited && ' · not saved yet'}
            {(about as Part).hasProblem && ' · doesn’t work'}
          </span>
        )}
      </div>
      <svg
        ref={svg}
        viewBox={`0 0 ${shapes.width} ${shapes.height}`}
        width={shapes.width * shapes.unit}
        height={shapes.height * shapes.unit}
        onPointerOver={(event: PointerEvent) => setPointed(nameAt(event.target))}
        onPointerLeave={() => setPointed(null)}
        onFocus={(event) => setFocused(nameAt(event.target))}
        onBlur={() => setFocused(null)}
        onClick={(event) => {
          const name = nameAt(event.target);
          if (name) openPart(name);
        }}
        onKeyDown={onKeyDown}
      >
        <defs>
          <pattern id={`${id}-hatch`} width={shapes.hatch} height={shapes.hatch} patternUnits="userSpaceOnUse" patternTransform="rotate(-45)">
            <rect className="hatch-line" width={shapes.hatch * 0.3} height={shapes.hatch} />
          </pattern>
          {stripes.map(({ key, moves, isBelow }) => (
            <linearGradient
              key={key} id={`${id}-${key}`} data-stripes={key} gradientUnits="userSpaceOnUse" spreadMethod="repeat"
              x1="0" y1="0" x2={(STRIPE * shapes.width) / 2} y2={(STRIPE * shapes.width) / 2}
            >
              {moves.colours.map((_, i) => (
                <stop
                  key={i} offset={i / moves.colours.length} className={isBelow ? 'dimmed' : ''}
                  style={{ '--led': moves.colours[(moves.colours.length - i) % moves.colours.length] } as React.CSSProperties}
                />
              ))}
            </linearGradient>
          ))}
        </defs>
        <Case shapes={shapes} trim={trim} id={`${id}-case`} />
        {shapes.fins.map((fin, i) => {
          const led = look.fins[i] ?? null;
          return (
            <g key={i} className={names({ fin: true, lit: !!led?.colour })} data-fin={i} style={lit(led)}>
              <path className="light" d={fin.body} />
              <path className="edge line" d={fin.edge} />
            </g>
          );
        })}
        {shapes.posts && (
          <g className={names({ posts: true, lit: !!look.posts.colour })} data-posts="" style={lit(look.posts)}>
            <path className="glow" d={shapes.posts.glow} />
            <path className="light" d={shapes.posts.light} />
          </g>
        )}
        {shapes.balls.map((ball) => (
          <BallView key={ball.side} shapes={ball} ball={look.balls[ball.side === 'left' ? 0 : 1]} isOpen={openName === ball.side} />
        ))}
        {shapes.parts.map((part) => {
          const shown = look.parts[part.name];
          return shown && (
            <PartView
              key={part.name} shapes={part} part={shown} font={font} led={shown.leds[turn] ?? shown.leds[0] ?? null}
              isOpen={openName === part.name} isFirst={part.name === first} hatch={shapes.isPixels ? null : `url(#${id}-hatch)`}
              fill={stripeOf(stripes, shown.leds[turn] ?? shown.leds[0], id)}
            />
          );
        })}
      </svg>
    </div>
  );
}

const lit = (led: Led | null | undefined) => (led?.colour ? ({ '--led': led.colour } as React.CSSProperties) : undefined);

const Case = memo(function Case({ shapes, trim, id }: { shapes: Geometry; trim?: TrimShape[]; id: string }) {
  const place = trim?.length ? shapes.trim : null;
  const drawn = shapes.case.map(({ name, path }, i) => <path key={i} className={name} d={path} />);
  if (!place) return <g className="case">{drawn}</g>;
  return (
    <g className="case">
      <clipPath id={id}><path d={place.clip} /></clipPath>
      {drawn.slice(0, place.before)}
      <g className="trim" clipPath={`url(#${id})`}>
        {place.halves.map((half) => (
          <g key={half} transform={half}>
            {trim!.map(({ d, fill = 'none', stroke = 'none', width = 6 }, i) => <path key={i} d={d} style={{ fill, stroke, strokeWidth: width }} />)}
          </g>
        ))}
      </g>
      {drawn.slice(place.before)}
    </g>
  );
});

const BallView = memo(function BallView({ shapes, ball, isOpen }: { shapes: BallShapes; ball: Ball; isOpen: boolean }) {
  return (
    <g
      className={names({ part: true, ball: true, open: isOpen, changed: ball.isChanged, edited: ball.isEdited })}
      data-part={shapes.side} role="button" tabIndex={-1} aria-label={`${ball.title}: ${ball.words}`}
    >
      <path className="body" d={shapes.body} />
      <path className="shine" d={shapes.shine} />
      <path className="edge line" d={shapes.edge} />
      <path className="dpad-cap" d={shapes.cap} />
      <path className="dpad-edge line" d={shapes.capEdge} />
    </g>
  );
});

interface PartProps {
  shapes: PartShapes;
  part: Part;
  led: Led | null;
  font: Font;
  isOpen: boolean;
  isFirst: boolean;
  /** what a smooth board's hatch is filled with */
  hatch: string | null;
  /** and what a led that's in stripes is */
  fill: string | undefined;
}

const PartView = memo(function PartView({ shapes, part, led, font, isOpen, isFirst, hatch, fill }: PartProps) {
  const { light } = shapes;
  const isLit = !!led?.colour && !!light;
  const isBelow = isLit && led.isBelow;
  const isFaint = part.caps.every((cap) => cap.isBelow);
  const text = part.caps.length > 1 ? turns(part) : (part.caps[0]?.text ?? '');
  const ink = isLit && light.way === 'whole' ? { '--ink': inkOnHex(led.colour!) } : {};
  return (
    <g
      className={names({
        part: true, [shapes.kind]: true, lit: isLit, below: isBelow, faint: isFaint, open: isOpen, base: !!led?.isBase,
        changed: part.isChanged, edited: part.isEdited, problem: part.hasProblem, arrow: light?.way === 'arrow',
      })}
      data-part={shapes.name} role="button" tabIndex={isFirst ? 0 : -1} aria-label={`${part.title}: ${part.words}`}
      style={{ ...lit(isLit ? led : null), ...ink } as React.CSSProperties}
    >
      {shapes.hit && <path className="hit" d={shapes.hit} />}
      <path className="body" d={shapes.body} />
      {shapes.face && <path className="face" d={shapes.face} />}
      {isLit && light.glow && !isBelow && <path className="glow" d={light.glow} />}
      {isLit && <path className="light" d={light.path} style={fill ? { fill } : undefined} />}
      {isLit && light.ridges && <path className="ridges" d={light.ridges} />}
      {isBelow && <path className="hatch" d={light.hatch()} style={hatch ? { fill: hatch } : undefined} />}
      <path className="edge line" d={shapes.edge} />
      {shapes.text && text && <Legend text={text} place={shapes.text} font={font} />}
      {part.isChanged && !part.hasProblem && <path className="notch" d={shapes.notch()} />}
      {part.hasProblem && <path className="notch bad" d={shapes.notch()} />}
      {part.isEdited && <path className="dot" d={shapes.dot()} />}
      {part.hasHaptic && <path className="squiggle" d={shapes.squiggle()} />}
    </g>
  );
});

/** What an encoder's turns do, or what the layer calls it. */
function turns({ caps, label }: Part): string {
  if (label) return label;
  const [back, on] = caps.map((cap) => cap.text || '–');
  return caps.some((cap) => cap.text) ? `⟲ ${back}  ⟳ ${on}` : '';
}

function Legend({ text, place, font }: { text: string; place: TextPlace; font: Font }) {
  const { lines, size } = fit(text, { ...place, tall: font.tall }, font.measure);
  const top = place.y + (place.height - lines.length * size * font.tall) / 2 + size * font.down;
  return (
    <text transform={`matrix(${place.matrix.join(' ')})`} fontSize={size} textAnchor="middle">
      {lines.map((line, i) => (
        <tspan key={i} x={place.x + place.width / 2} y={top + i * size * font.tall}>{line}</tspan>
      ))}
    </text>
  );
}

// ---- leds that move

interface Stripes {
  key: string;
  moves: Moves;
  isBelow: boolean;
}

const keyOf = (moves: Moves, isBelow: boolean) => `${isBelow ? 'below' : 'own'}-${moves.period}-${moves.colours.join('')}`;

/** Every animation in stripes once, as leds that have the same one share a gradient. */
function useStripes(look: Look): Stripes[] {
  return useMemo(() => {
    const all = new Map<string, Stripes>();
    for (const { leds } of Object.values(look.parts)) {
      for (const { moves, isBelow } of leds) {
        if (!moves?.isStriped) continue;
        const key = keyOf(moves, isBelow);
        if (!all.has(key)) all.set(key, { key: `stripes-${all.size}`, moves, isBelow });
      }
    }
    return [...all.values()];
  }, [look.parts]);
}

function stripeOf(stripes: Stripes[], led: Led | undefined, id: string): string | undefined {
  const { moves, isBelow } = led ?? {};
  if (!moves?.isStriped) return undefined;
  const stripe = stripes.find((one) => keyOf(one.moves, one.isBelow) === keyOf(moves, !!isBelow));
  return stripe && `url(#${id}-${stripe.key})`;
}

/** Between two pictures of an animation, in ms. */
const STEP = 50;

/** Moves the leds that have an animation, without React: only their colours change. The browser stops it while the window's hidden. */
function useMoves(svg: React.RefObject<SVGSVGElement | null>, shapes: Geometry, look: Look, stripes: Stripes[], turn: number) {
  useEffect(() => {
    const root = svg.current;
    if (!root || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const find = (query: string) => root.querySelector<SVGElement>(query);
    const all: { element: SVGElement; led: Led; moves: Moves; across: number }[] = [];
    const add = (element: SVGElement | null, led: Led | null | undefined, across: number) => {
      if (element && led?.moves && !led.moves.isStriped) all.push({ element, led, moves: led.moves, across });
    };
    for (const part of shapes.parts) {
      const leds = look.parts[part.name]?.leds;
      add(find(`[data-part="${part.name}"]`), leds?.[turn] ?? leds?.[0], (part.bounds[0] + part.bounds[2]) / 2 / shapes.width);
    }
    look.fins.forEach((led, i) => add(find(`[data-fin="${i}"]`), led, 0));
    add(find('[data-posts]'), look.posts, 0);
    const moving = stripes.map((stripe) => ({ ...stripe, element: find(`[data-stripes="${stripe.key}"]`) }));
    if (all.length === 0 && moving.length === 0) return;
    let [frame, last] = [0, 0];
    const step = (now: number) => {
      frame = requestAnimationFrame(step);
      if (now - last < STEP - 5) return;
      last = now;
      for (const { element, moves, across } of all) element.style.setProperty('--led', colourAt(moves, phaseAt(moves, now, across)));
      for (const { element, moves } of moving) {
        const by = (phaseAt(moves, now, 0) * STRIPE * shapes.width) / 2;
        element?.setAttribute('gradientTransform', `translate(${by} ${by})`);
      }
    };
    frame = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(frame);
      // the colour that it has without its animation, which React doesn't know was taken away
      for (const { element, led } of all) if (led.colour) element.style.setProperty('--led', led.colour);
    };
  }, [svg, shapes, look, stripes, turn]);
}
