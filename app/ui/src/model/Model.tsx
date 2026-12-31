// The keyboard in 3D with a layer on it. Its parts are also buttons that nobody sees, for the keyboard and for screen readers.

import { type KeyboardEvent, type PointerEvent, useEffect, useMemo, useRef, useState } from 'react';

import deviceFile from '../../../../devices/arcboard_mk22.json' with { type: 'json' };
import { type Spot, inOrder, isWay, nearest } from '../board/focus.ts';
import type { Device } from '../board/geometry.ts';
import { names } from '../controls.tsx';
import type { Ball, Look, Open, Part } from '../types.ts';
import { Marks, Said, marksOf } from './Marks.tsx';
import { glowOf } from './glow.ts';
import { type Holder, type Turn, type View, type Shown, theScene } from './scene.ts';

/** A wing's logo and what's around it are one thing to click, and its editor has both. */
const PARTS = inOrder([
  ...(deviceFile as Device).parts.flatMap(({ names: both, kind }) => both.map((name) => ({ name, kind: kind as Spot['kind'] })))
    .filter(({ name }) => !name.endsWith('_PANEL_SURROUND')),
  ...(['left', 'right'] as const).map((name) => ({ name, kind: 'ball' as const })),
]);
const BALLS = ['left', 'right'];

/** The scene's name for a part, and back. */
export const inScene = (name: string) => (name === 'left' ? 'L_ball' : name === 'right' ? 'R_ball' : name.replace(/_PANEL_.*/, '_PANEL'));
const inLook = (part: string) => (part === 'L_ball' ? 'left' : part === 'R_ball' ? 'right' : part.endsWith('_PANEL') ? `${part}_LOGO` : part);
export const openOf = (name: string): Exclude<Open, 'layer'> => (name === 'left' || name === 'right' ? { ball: name } : { part: name });
export const nameOf = (open: Exclude<Open, 'layer'>) => ('part' in open ? open.part : open.ball);
const isPanel = (name: string) => name.includes('_PANEL');

/** What the scene shows of a layer. `turn` is which of an encoder's leds are on: at rest, turned left or right. */
export function useLayer(look: Look, turned: string | null = null, turn = 0): Pick<View, 'looks' | 'fins' | 'screen'> {
  return useMemo(() => ({
    looks: Object.fromEntries(Object.entries(look.parts).map(([name, { caps, leds }]): [string, Shown] => [name, {
      text: caps.map((cap) => cap.text).filter(Boolean).join(' '),
      glow: glowOf((name === turned ? leds[turn] : undefined) ?? leds[0] ?? null, name),
      isBelow: caps.every((cap) => cap.isBelow),
    }])),
    fins: look.fins.map((led, i) => led && glowOf(led, `fin${i}`)),
    screen: look.screen,
  }), [look, turned, turn]);
}

/** Where the one scene is while this is on the page. A computer that can't draw it still has the parts, as a list of buttons. */
function useScene(view: View) {
  const [hasFailed, setFailed] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const holder = useRef<Holder | null>(null);
  const first = useRef(view);
  useEffect(() => {
    const own: Holder = { box: box.current!, view: first.current };
    try {
      theScene().enter(own);
    } catch (why) {
      console.error(why);
      return setFailed(true);
    }
    holder.current = own;
    return () => theScene().leave(own);
  }, []);
  useEffect(() => {
    if (!holder.current) return;
    holder.current.view = view;
    theScene().changed(holder.current);
  });
  useEffect(() => (hasFailed ? undefined : byHand(box.current!)), [hasFailed]);
  return { box, hasFailed };
}

/** The wheel zooms to the pointer, and the middle button turns the keyboard until it's let go. Meanwhile nothing's pointed at. */
function byHand(box: HTMLElement) {
  let from: { id: number; x: number; y: number } | null = null;
  const all: { [name in 'wheel' | 'mousedown' | 'pointerdown' | 'pointermove' | 'pointerup' | 'pointercancel']?: (event: never) => void } = {
    wheel: (event: WheelEvent) => {
      event.preventDefault();
      // some mice count in lines
      theScene().closer(event.deltaY * (event.deltaMode ? 16 : 1), event.clientX, event.clientY);
    },
    // or the browser starts to scroll with it
    mousedown: (event: MouseEvent) => event.button === 1 && event.preventDefault(),
    pointerdown: (event: globalThis.PointerEvent) => {
      if (event.button !== 1) return;
      from = { id: event.pointerId, x: event.clientX, y: event.clientY };
      box.setPointerCapture(event.pointerId);
      box.classList.add('turning');
      theScene().hover(null);
    },
    pointermove: (event: globalThis.PointerEvent) => {
      if (from?.id !== event.pointerId) return;
      event.stopPropagation();
      theScene().turnBy(event.clientX - from.x, event.clientY - from.y);
      Object.assign(from, { x: event.clientX, y: event.clientY });
    },
    pointerup: (event: globalThis.PointerEvent) => event.button === 1 && letGo(),
    pointercancel: () => letGo(),
  };
  const letGo = () => {
    if (!from) return;
    from = null;
    box.classList.remove('turning');
    theScene().letGo();
  };
  // the wheel's has to be able to keep the page from scrolling, which React's own can't
  for (const [name, hear] of Object.entries(all)) box.addEventListener(name, hear as EventListener, { passive: false });
  return () => {
    letGo();
    for (const [name, hear] of Object.entries(all)) box.removeEventListener(name, hear as EventListener);
  };
}

/** What the caps have on them: what's on the real ones, or what their keys do. */
export type Legends = 'printed' | 'assigned';

interface ModelProps {
  look: Look;
  legends: Legends;
  hasPalm: boolean;
  /** something else has the scene for now */
  isAway: boolean;
  onOpen(open: Open): void;
}

/** All of it, to pick a part from. */
export function Model({ look, legends, hasPalm, isAway, onOpen }: ModelProps) {
  const view: View = { part: null, ...useLayer(look), legends, hasPalm, background: null };
  const { box, hasFailed } = useScene(view);
  const over = useRef<HTMLDivElement>(null);
  const [pointed, setPointed] = useState<{ name: string; x: number; y: number } | null>(null);
  const [focused, setFocused] = useState<string | null>(null);
  const spots = useRef<Spot[]>([]);
  const marks = useMemo(() => marksOf(look, legends === 'assigned'), [look, legends]);

  // the buttons and the marks go where the parts are
  useEffect(() => {
    let at = -1;
    if (isAway || hasFailed) return;
    return theScene().follow(() => {
      if (at === theScene().moved) return;
      at = theScene().moved;
      spots.current = PARTS.flatMap(({ name, kind }) => {
        const bounds = theScene().box(inScene(name));
        return bounds ? [{ name, kind, bounds }] : [];
      });
      for (const { name, bounds: [left, top, right, bottom] } of spots.current) {
        const button = over.current?.querySelector<HTMLElement>(`[data-part="${name}"]`);
        if (button) Object.assign(button.style, { left: `${left}px`, top: `${top}px`, width: `${right - left}px`, height: `${bottom - top}px` });
      }
    });
  }, [isAway, hasFailed]);
  /** what was opened with the keyboard, to go on from there once it's closed */
  const last = useRef<string | null>(null);
  useEffect(() => {
    if (isAway || !last.current) return;
    goTo(last.current);
    last.current = null;
  }, [isAway]);

  const about = (name: string): Ball | Part | undefined => (BALLS.includes(name) ? look.balls[name === 'left' ? 0 : 1] : look.parts[name]);
  const point = (event: PointerEvent<HTMLDivElement>) => {
    const part = theScene().at(event.clientX, event.clientY);
    theScene().hover(part);
    setPointed(part ? { name: inLook(part), x: event.clientX, y: event.clientY } : null);
  };
  const leave = () => {
    theScene().hover(null);
    setPointed(null);
  };
  const goTo = (name: string) => over.current?.querySelector<HTMLElement>(`[data-part="${name}"]`)?.focus();
  const onKeyDown = (event: KeyboardEvent) => {
    const name = (event.target as HTMLElement).dataset.part;
    if (!name || event.metaKey || event.ctrlKey || event.altKey) return;
    const at = PARTS.findIndex((part) => part.name === name);
    if (event.key === 'Tab') {
      // past the ends, Tab goes on to what's next to the keyboard
      const next = PARTS[at + (event.shiftKey ? -1 : 1)];
      if (!next) return;
      goTo(next.name);
    } else if (isWay(event.key)) {
      const from = spots.current.find((spot) => spot.name === name);
      const next = from && nearest(spots.current, from, event.key);
      if (next) goTo(next.name);
    } else return;
    event.preventDefault();
  };
  const first = focused ?? PARTS[0]!.name;
  const tip = pointed ?? (focused && spotOf(focused, spots.current, over.current));
  const said = tip && about(tip.name);
  return (
    <div
      className={names({ model: true, failed: hasFailed })} ref={box} style={{ cursor: pointed ? 'pointer' : undefined }} {...(!hasFailed && { onPointerMove: point, onPointerLeave: leave })}
      onClick={({ clientX, clientY, target }) => {
        if (hasFailed || (target as Element).closest('[data-part]')) return;
        const part = theScene().at(clientX, clientY);
        if (part) leave(), onOpen(openOf(inLook(part)));
      }}
    >
      <div className="spots" ref={over} onKeyDown={onKeyDown} onFocus={({ target }) => target.matches(':focus-visible') && setFocused(target.dataset.part!)} onBlur={() => setFocused(null)}>
        {PARTS.map(({ name }) => {
          const { title = name, words = '', isEdited = false } = about(name) ?? {};
          return (
            <button
              key={name} type="button" data-part={name} tabIndex={name === first ? 0 : -1} aria-label={`${title}: ${words}`}
              className={names({ edited: isEdited })} onClick={({ detail }) => {
                if (!hasFailed) leave();
                if (!detail) last.current = name;
                onOpen(openOf(name));
              }}
            />
          );
        })}
      </div>
      {!isAway && !hasFailed && <Marks of={marks} />}
      {said && !isAway && (
        <div className="tip" style={{ top: tip.y + 16, ...(tip.x > innerWidth - 260 ? { right: innerWidth - tip.x + 10 } : { left: tip.x + 14 }) }}>
          <b>{said.words || 'None'}</b>
          <span>{isPanel(tip.name) ? `${tip.name.startsWith('L') ? 'Left' : 'Right'} wing’s LED panel` : said.title}</span>
          <Said about={said} />
        </div>
      )}
    </div>
  );
}

function spotOf(name: string, spots: Spot[], over: HTMLElement | null) {
  const spot = spots.find((one) => one.name === name);
  const box = over?.getBoundingClientRect();
  return spot && box ? { name, x: box.left + spot.bounds[2], y: box.top + spot.bounds[1] } : null;
}

interface CloseProps {
  look: Look;
  /** the scene's name for it */
  part: string;
  legends: Legends;
  /** which way an encoder turns right now, 1 left and 2 right */
  turn: number;
  roll?: number;
  /** what's around it: black, or the page */
  isBare?: boolean;
  onTurn?(turn: number): void;
  onPick?(name: string): void;
}

/** One part from close by. */
export function Close({ look, part, legends, turn, roll, isBare, onTurn, onPick }: CloseProps) {
  const way: Turn = turn === 1 ? 'left' : turn === 2 ? 'right' : null;
  const { box, hasFailed } = useScene({ part, ...useLayer(look, part, turn), legends, turn: way, background: isBare ? null : '#0c0d0f', ...(roll !== undefined && { roll }) });
  const turnOf = (one: string | null) => (one === 'turn-left' ? 1 : one === 'turn-right' ? 2 : 0);
  const isDpad = part.includes('_DPAD_');
  return (
    <div
      className="model" ref={box} aria-hidden="true"
      onPointerMove={({ clientX, clientY }) => {
        if (hasFailed) return;
        const now = turnOf(theScene().at(clientX, clientY));
        if (onTurn && now !== turn) onTurn(now);
      }}
      onPointerLeave={() => turn && onTurn?.(0)}
      onClick={({ clientX, clientY }) => {
        if (hasFailed) return;
        const at = isDpad ? theScene().at(clientX, clientY) : null;
        if (at?.startsWith(part.slice(0, 6)) && at !== part) onPick?.(at);
        const way = onTurn && theScene().at(clientX, clientY);
        if (way?.startsWith('turn-')) onPick?.(way);
      }}
    />
  );
}
