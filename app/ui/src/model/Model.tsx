// The keyboard or the pedals in 3D with a layer on it. Its parts are also buttons that nobody sees, for the keyboard and for screen readers.

import { type KeyboardEvent, type PointerEvent, useEffect, useMemo, useRef, useState } from 'react';

import keyboardFile from '../../../../devices/arcboard_mk22.json' with { type: 'json' };
import pedalsFile from '../../../../devices/arcpedals_mk2.json' with { type: 'json' };
import { names } from '../controls.tsx';
import type { Ball, Look, Open, Part } from '../types.ts';
import { Marks, Said, marksOf } from './Marks.tsx';
import { groupOf } from './coats.ts';
import { type Device, type Spot, inOrder, isWay, nearest } from './focus.ts';
import { glowOf } from './glow.ts';
import { theKeyboard } from './keyboard.ts';
import { thePedals } from './pedals.ts';
import type { Holder, Scene, Turn, View, Shown } from './scene.ts';

/** What's drawn: its parts, in the order that Tab goes through them, and the scene it's in. */
interface Drawn {
  parts: Omit<Spot, 'bounds'>[];
  scene(): Scene;
}
const partsIn = (file: Device) => file.parts.flatMap(({ names: both, kind }) => both.map((name) => ({ name, kind: kind as Spot['kind'] })));
const KEYBOARD: Drawn = {
  // a wing's logo and what's around it are one thing to click, and its editor has both
  parts: inOrder([
    ...partsIn(keyboardFile).filter(({ name }) => !name.endsWith('_PANEL_SURROUND')),
    ...(['left', 'right'] as const).map((name) => ({ name, kind: 'ball' as const })),
  ]),
  scene: theKeyboard,
};
const PEDALS: Drawn = { parts: inOrder(partsIn(pedalsFile)), scene: thePedals };
const BALLS = ['left', 'right'];

/** The scene's name for a part, and back. */
export const inScene = (name: string) => (name === 'left' ? 'L_ball' : name === 'right' ? 'R_ball' : name.replace(/_PANEL_.*/, '_PANEL'));
export const inLook = (part: string) => (part === 'L_ball' ? 'left' : part === 'R_ball' ? 'right' : part.endsWith('_PANEL') ? `${part}_LOGO` : part);
export const openOf = (name: string): Exclude<Open, 'layer'> => (name === 'left' || name === 'right' ? { ball: name } : { part: name });
export const nameOf = (open: Exclude<Open, 'layer'>) => ('part' in open ? open.part : open.ball);
const isPanel = (name: string) => name.includes('_PANEL');
/** What can be picked together with others: a ball, a led panel and a pedal can't. */
const isKey = (name: string) => !BALLS.includes(name) && !isPanel(name) && !name.startsWith('PEDAL');
/** In the order of the keyboard, so what's copied is pasted in the same. */
const inOrderOf = (chosen: Set<string>) => KEYBOARD.parts.flatMap(({ name }) => (chosen.has(name) ? [name] : []));
/** How far the pointer goes with the button down before it's a drag, in pixels. */
const DRAG = 6;

/** What the scene shows of a layer. `turn` is which of an encoder's leds are on: at rest, turned left or right. */
export function useLayer(look: Look, turned: string | null = null, turn = 0): Pick<View, 'looks' | 'fins' | 'tunnels' | 'screen'> {
  return useMemo(() => ({
    looks: Object.fromEntries(Object.entries(look.parts).map(([name, { caps, leds }]): [string, Shown] => [name, {
      text: caps.map((cap) => cap.text).filter(Boolean).join(' '),
      glow: glowOf((name === turned ? leds[turn] : undefined) ?? leds[0] ?? null, name),
      isBelow: caps.every((cap) => cap.isBelow),
    }])),
    fins: look.fins.map((led, i) => led && glowOf(led, `fin${i}`)),
    tunnels: glowOf(look.posts, 'tunnels'),
    screen: look.screen,
  }), [look, turned, turn]);
}

/** Where the one scene is while this is on the page. A computer that can't draw it still has the parts, as a list of buttons. */
function useScene(view: View, theScene = theKeyboard) {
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
  }, [theScene]);
  useEffect(() => {
    if (!holder.current) return;
    holder.current.view = view;
    theScene().changed(holder.current);
  });
  useEffect(() => (hasFailed ? undefined : byHand(box.current!, theScene())), [hasFailed, theScene]);
  return { box, hasFailed };
}

/** The wheel zooms to the pointer, and the middle button turns it all until it's let go, or locks it with the right one. Meanwhile nothing's pointed at. */
function byHand(box: HTMLElement, scene: Scene) {
  let from: { id: number; x: number; y: number } | null = null;
  const all: { [name in 'wheel' | 'mousedown' | 'pointerdown' | 'pointermove' | 'pointerup' | 'pointercancel']?: (event: never) => void } = {
    wheel: (event: WheelEvent) => {
      event.preventDefault();
      // some mice count in lines
      scene.closer(event.deltaY * (event.deltaMode ? 16 : 1), event.clientX, event.clientY);
    },
    mousedown: (event: MouseEvent) => {
      // or the browser starts to scroll with it
      if (event.button === 1) event.preventDefault();
      // a second button is no pointerdown, but it's this
      if (event.button === 2 && from) scene.lock(), release();
    },
    pointerdown: (event: globalThis.PointerEvent) => {
      if (event.button !== 1) return;
      from = { id: event.pointerId, x: event.clientX, y: event.clientY };
      box.setPointerCapture(event.pointerId);
      box.classList.add('turning');
      scene.hover(null);
    },
    pointermove: (event: globalThis.PointerEvent) => {
      if (from?.id !== event.pointerId) return;
      event.stopPropagation();
      scene.turnBy(event.clientX - from.x, event.clientY - from.y);
      Object.assign(from, { x: event.clientX, y: event.clientY });
    },
    pointerup: (event: globalThis.PointerEvent) => event.button === 1 && letGo(),
    pointercancel: () => letGo(),
  };
  const release = () => {
    from = null;
    box.classList.remove('turning');
  };
  const letGo = () => {
    if (!from) return;
    release();
    scene.letGo();
  };
  // the wheel's has to be able to keep the page from scrolling, which React's own can't
  for (const [name, hear] of Object.entries(all)) box.addEventListener(name, hear as EventListener, { passive: false });
  return () => {
    letGo();
    for (const [name, hear] of Object.entries(all)) box.removeEventListener(name, hear as EventListener);
  };
}

/** How long a click waits for a second one, in ms. */
const DOUBLE = 250;

/** A double click puts the camera back. Only where it's locked does a click wait to see whether it's the first of two. */
function useClicks(theScene: () => Scene) {
  const waiting = useRef(0);
  useEffect(() => () => clearTimeout(waiting.current), []);
  return ({ detail, shiftKey }: { detail: number; shiftKey: boolean }, act: () => void) => {
    clearTimeout(waiting.current);
    if (detail > 1 && !shiftKey && theScene().isAway) theScene().putBack();
    else if (theScene().isLocked && !shiftKey) waiting.current = window.setTimeout(act, DOUBLE);
    else act();
  };
}

/** What the caps have on them: what's on the real ones, or what their keys do. */
export type Legends = 'printed' | 'assigned';

interface ModelProps {
  look: Look;
  isPedals?: boolean;
  legends: Legends;
  hasPalm?: boolean;
  /** something else has the scene for now */
  isAway: boolean;
  /** the keys that are picked together, which the pedals have none of */
  chosen?: string[];
  onChoose?(chosen: string[]): void;
  onOpen(open: Open): void;
}

const NONE: string[] = [];

/** All of it, to pick a part from. */
export function Model({ look, isPedals = false, legends, hasPalm = true, isAway, chosen = NONE, onChoose, onOpen }: ModelProps) {
  const { parts: PARTS, scene: theScene } = isPedals ? PEDALS : KEYBOARD;
  const view: View = { part: null, ...useLayer(look), legends, hasPalm, background: null, isCovered: isPedals && isAway };
  const { box, hasFailed } = useScene(view, theScene);
  const clicked = useClicks(theScene);
  const over = useRef<HTMLDivElement>(null);
  const [pointed, setPointed] = useState<{ name: string; x: number; y: number } | null>(null);
  const [focused, setFocused] = useState<string | null>(null);
  const spots = useRef<Spot[]>([]);
  /** a box that's being drawn round some keys, in the window */
  const [drawn, setDrawn] = useState<{ x: number; y: number; toX: number; toY: number } | null>(null);
  /** where the button went down, and whether the click that comes after it was a drag's */
  const down = useRef<{ x: number; y: number; id: number } | null>(null);
  const wasDrag = useRef(false);
  const turn = (name: string) => {
    if (!isKey(name)) return;
    const next = new Set(chosen);
    if (!next.delete(name)) next.add(name);
    onChoose?.(inOrderOf(next));
  };
  const within = ({ x, y, toX, toY }: { x: number; y: number; toX: number; toY: number }) => {
    const { left, top } = box.current!.getBoundingClientRect();
    const isIn = (at: number, one: number, other: number) => at >= Math.min(one, other) && at <= Math.max(one, other);
    return spots.current.flatMap(({ name, bounds: [a, b, c, d] }) => (
      isKey(name) && isIn(left + (a + c) / 2, x, toX) && isIn(top + (b + d) / 2, y, toY) ? [name] : []
    ));
  };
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
  }, [isAway, hasFailed, PARTS, theScene]);
  /** what was opened with the keyboard, to go on from there once it's closed */
  const last = useRef<string | null>(null);
  useEffect(() => {
    if (isAway || !last.current) return;
    goTo(last.current);
    last.current = null;
  }, [isAway]);

  const about = (name: string): Ball | Part | undefined => (BALLS.includes(name) ? look.balls[name === 'left' ? 0 : 1] : look.parts[name]);
  const point = (event: PointerEvent<HTMLDivElement>) => {
    const from = down.current;
    if (onChoose && from && from.id === event.pointerId) {
      const now = { x: from.x, y: from.y, toX: event.clientX, toY: event.clientY };
      if (drawn || Math.hypot(now.toX - now.x, now.toY - now.y) > DRAG) {
        if (!drawn) event.currentTarget.setPointerCapture(event.pointerId), leave();
        return setDrawn(now);
      }
    }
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
    if (event.key === ' ' && event.shiftKey) {
      turn(name);
    } else if (event.key === 'Tab') {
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
      className={names({ model: true, 'no-palms': !hasPalm, failed: hasFailed })} ref={box} style={{ cursor: pointed ? 'pointer' : undefined }} {...(!hasFailed && { onPointerMove: point, onPointerLeave: leave })}
      onPointerDown={({ button, clientX, clientY, pointerId, target }) => {
        wasDrag.current = false;
        if (button === 0 && !hasFailed && !(target as Element).closest('button')) down.current = { x: clientX, y: clientY, id: pointerId };
      }}
      onPointerUp={({ shiftKey }) => {
        down.current = null;
        if (!drawn) return;
        wasDrag.current = true;
        onChoose?.(inOrderOf(new Set([...(shiftKey ? chosen : []), ...within(drawn)])));
        setDrawn(null);
      }}
      onPointerCancel={() => ((down.current = null), setDrawn(null))}
      onClick={({ clientX, clientY, shiftKey, target, detail }) => {
        if (hasFailed || wasDrag.current || (target as Element).closest('[data-part]')) return;
        const part = theScene().at(clientX, clientY);
        clicked({ detail, shiftKey }, () => {
          if (!part) return onChoose?.([]);
          if (shiftKey) turn(inLook(part));
          else leave(), onOpen(openOf(inLook(part)));
        });
      }}
    >
      <div className="spots" ref={over} onKeyDown={onKeyDown} onFocus={({ target }) => target.matches(':focus-visible') && setFocused(target.dataset.part!)} onBlur={() => setFocused(null)}>
        {PARTS.map(({ name }) => {
          const { title = name, words = '', isEdited = false } = about(name) ?? {};
          return (
            <button
              key={name} type="button" data-part={name} tabIndex={name === first ? 0 : -1} aria-label={`${title}: ${words}`}
              className={names({ edited: isEdited, chosen: chosen.includes(name) })} {...(isKey(name) && { 'aria-pressed': chosen.includes(name) })}
              onClick={({ detail, shiftKey }) => {
                if (shiftKey) return turn(name);
                if (!hasFailed) leave();
                if (!detail) last.current = name;
                onOpen(openOf(name));
              }}
            />
          );
        })}
      </div>
      {!isAway && !hasFailed && <Marks of={marks} scene={theScene()} isPedals={isPedals} />}
      {drawn && (
        <div
          className="drawn"
          style={{ left: Math.min(drawn.x, drawn.toX), top: Math.min(drawn.y, drawn.toY), width: Math.abs(drawn.toX - drawn.x), height: Math.abs(drawn.toY - drawn.y) }}
        />
      )}
      {said && !isAway && !drawn && (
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
  const isPedals = part.startsWith('PEDAL');
  const { scene: theScene } = isPedals ? PEDALS : KEYBOARD;
  const { box, hasFailed } = useScene({ part, ...useLayer(look, part, turn), legends, turn: way, background: isBare ? null : '#0c0d0f', ...(roll !== undefined && { roll }) }, theScene);
  const clicked = useClicks(theScene);
  const turnOf = (one: string | null) => (one === 'turn-left' ? 1 : one === 'turn-right' ? 2 : 0);
  const isDpad = part.includes('_DPAD_');
  useEffect(() => () => theScene().hover(null), [theScene]);
  return (
    <div
      className="model" ref={box} aria-hidden="true"
      onPointerMove={({ clientX, clientY }) => {
        if (hasFailed) return;
        const at = theScene().at(clientX, clientY);
        if (isDpad) theScene().hover(at);
        const now = turnOf(at);
        if (onTurn && now !== turn) onTurn(now);
      }}
      onPointerLeave={() => {
        if (isDpad) theScene().hover(null);
        if (turn) onTurn?.(0);
      }}
      onClick={({ clientX, clientY, detail, shiftKey }) => {
        if (hasFailed) return;
        const at = theScene().at(clientX, clientY);
        clicked({ detail, shiftKey }, () => {
          if ((isDpad || isPedals) && at?.startsWith(part.slice(0, isPedals ? 8 : 6)) && at !== part) onPick?.(at);
          if (onTurn && at?.startsWith('turn-')) onPick?.(at);
        });
      }}
    />
  );
}

interface PiecesProps {
  look: Look;
  hasPalm: boolean;
  isLit: boolean;
  /** what lights up for a moment, as what the next colour goes on */
  marked: string[];
  onPick(piece: string): void;
}

/** All of it as printed pieces, for what colour each has. A drag turns it, and it stays there. */
export function Pieces({ look, hasPalm, isLit, marked, onPick }: PiecesProps) {
  const { box, hasFailed } = useScene({ part: null, ...useLayer(look), legends: 'printed', hasPalm, isDark: !isLit, background: null, isLoose: true, marked });
  const from = useRef<{ x: number; y: number; id: number; isDrag: boolean } | null>(null);
  const wasDrag = useRef(false);
  const clicked = useClicks(theKeyboard);
  const at = (x: number, y: number) => {
    const piece = theKeyboard().pieceAt(x, y);
    return piece && groupOf(piece) ? piece : null;
  };
  if (hasFailed) return <p className="note">This computer can’t show the keyboard in 3D. Pick a part in the list.</p>;
  return (
    <div
      className="model pieces" ref={box} role="img" aria-label="The keyboard in these colours"
      onPointerDown={({ button, clientX, clientY, pointerId }) => {
        wasDrag.current = false;
        if (button === 0) from.current = { x: clientX, y: clientY, id: pointerId, isDrag: false };
      }}
      onPointerMove={(event) => {
        const { clientX, clientY, pointerId, currentTarget } = event;
        const held = from.current;
        if (!held || held.id !== pointerId) {
          const piece = at(clientX, clientY);
          theKeyboard().hover(piece);
          currentTarget.style.cursor = piece ? 'pointer' : '';
          return;
        }
        if (!held.isDrag && Math.hypot(clientX - held.x, clientY - held.y) <= DRAG) return;
        if (!held.isDrag) currentTarget.setPointerCapture(pointerId), theKeyboard().hover(null);
        theKeyboard().drag(clientX - held.x, clientY - held.y);
        from.current = { x: clientX, y: clientY, id: pointerId, isDrag: true };
        wasDrag.current = true;
      }}
      onPointerUp={() => (from.current = null)}
      onPointerCancel={() => (from.current = null)}
      onPointerLeave={() => theKeyboard().hover(null)}
      onClick={({ clientX, clientY, detail, shiftKey }) => {
        if (wasDrag.current) return;
        const piece = at(clientX, clientY);
        clicked({ detail, shiftKey }, () => piece && onPick(piece));
      }}
    />
  );
}
