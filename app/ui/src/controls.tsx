// The controls that the window is made of.

import {
  type ComponentProps, type InputHTMLAttributes, type ReactNode, type RefObject, useEffect, useLayoutEffect, useRef, useState,
} from 'react';

export const names = (all: Record<string, unknown>) => Object.keys(all).filter((name) => all[name]).join(' ');

interface ButtonProps extends ComponentProps<'button'> {
  look?: 'main-one' | 'danger' | 'plain';
  isSmall?: boolean;
  isOn?: boolean;
}

export function Button({ look, isSmall, isOn, className, ...more }: ButtonProps) {
  const all = names({ button: true, [look ?? '']: look, small: isSmall, on: isOn, [className ?? '']: className });
  return <button type="button" {...more} className={all} />;
}

interface SegmentsProps<T> {
  options: { value: T; title: string }[];
  /** the one that's set */
  on: T | null;
  /** the one that counts without being set here */
  below?: T | null;
  isTabs?: boolean;
  label: string;
  onPick(value: T): void;
}

export function Segments<T>({ options, on, below, isTabs, label, onPick }: SegmentsProps<T>) {
  return (
    <div className={names({ segments: true, tabs: isTabs })} role={isTabs ? 'tablist' : 'radiogroup'} aria-label={label}>
      {options.map(({ value, title }) => (
        <button
          key={title} type="button" role={isTabs ? 'tab' : 'radio'} aria-checked={isTabs ? undefined : value === on}
          aria-selected={isTabs ? value === on : undefined} onClick={() => onPick(value)}
          className={names({ on: value === on, below: on === null && value === below })}
        >
          {title}
        </button>
      ))}
    </div>
  );
}

interface TextProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'value' | 'onChange' | 'onSubmit'> {
  value: string;
  /** with each letter that's typed */
  onType?(text: string): void;
  /** once it's done: after Return, or when the field is left. Without this, letters are all there is */
  onDone?(text: string): void;
  field?: RefObject<HTMLInputElement | null>;
}

/** A field that keeps what's typed while it's typed, whatever comes back meanwhile. */
export function Text({ value, onType, onDone, field, ...more }: TextProps) {
  const [typed, setTyped] = useState<string | null>(null);
  const own = useRef<HTMLInputElement>(null);
  const input = field ?? own;
  const done = () => {
    if (typed !== null && typed !== value) onDone?.(typed);
    setTyped(null);
  };
  return (
    <input
      {...more} ref={input} className="field-text" type="text" value={typed ?? value} spellCheck={false} autoComplete="off"
      onChange={({ target }) => {
        setTyped(target.value);
        onType?.(target.value);
      }}
      onBlur={done}
      onKeyDown={(event) => {
        more.onKeyDown?.(event);
        if (event.defaultPrevented) return;
        if (event.key === 'Enter') done();
        if (event.key === 'Escape' && typed !== null && onDone) {
          setTyped(null);
          event.stopPropagation();
        }
      }}
    />
  );
}

const MARGIN = 10;

/** The bar at the bottom stays in reach: Undo and Save are there. */
const roomFor = (): [width: number, height: number] =>
  [window.innerWidth, document.querySelector('.foot')?.getBoundingClientRect().top ?? window.innerHeight];

interface PopoverProps {
  anchor: DOMRect;
  title: string;
  children: ReactNode;
  /** what isn't a click outside, next to the popover itself */
  spares?: string;
  /** under it, as a menu is */
  isUnder?: boolean;
  onClose(): void;
}

/** A box next to what it's about: beside it if there's room, so it stays in sight. */
export function Popover({ anchor, title, children, spares, isUnder, onClose }: PopoverProps) {
  const box = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState({ left: 0, top: 0, isPlaced: false });
  const [height, setHeight] = useState(0);
  const [size, setSize] = useState(roomFor);

  useEffect(() => {
    const resized = () => setSize(roomFor());
    window.addEventListener('resize', resized);
    const watch = new ResizeObserver(([entry]) => setHeight(entry!.borderBoxSize[0]!.blockSize));
    if (box.current) watch.observe(box.current);
    return () => {
      window.removeEventListener('resize', resized);
      watch.disconnect();
    };
  }, []);

  useLayoutEffect(() => {
    const own = box.current!.getBoundingClientRect();
    const [width, tall] = size;
    const within = (at: number, long: number, room: number) => Math.max(MARGIN, Math.min(at, room - long - MARGIN));
    const middle = [anchor.left + anchor.width / 2 - own.width / 2, anchor.top + anchor.height / 2 - own.height / 2] as const;
    const sides = [
      { left: anchor.right + MARGIN, top: middle[1], room: width - anchor.right },
      { left: anchor.left - own.width - MARGIN, top: middle[1], room: anchor.left },
    ].sort((a, b) => b.room - a.room);
    const beside = !isUnder && sides.find(({ room }) => room >= own.width + 2 * MARGIN);
    const { left, top } = beside || { left: isUnder ? anchor.left : middle[0], top: anchor.bottom + MARGIN };
    setPlace({ left: within(left, own.width, width), top: within(top, own.height, tall), isPlaced: true });
  }, [anchor, size, height, isUnder]);

  useEffect(() => {
    const pressed = ({ target }: PointerEvent) => {
      const element = target as Element;
      if (!box.current?.contains(element) && !(spares && element.closest(spares))) onClose();
    };
    const key = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape' && !event.defaultPrevented) onClose();
    };
    window.addEventListener('pointerdown', pressed);
    window.addEventListener('keydown', key);
    return () => {
      window.removeEventListener('pointerdown', pressed);
      window.removeEventListener('keydown', key);
    };
  }, [onClose, spares]);

  return (
    <div
      ref={box} className="popover" role="dialog" aria-label={title}
      style={{ left: place.left, top: place.top, maxHeight: size[1] - 2 * MARGIN, visibility: place.isPlaced ? 'visible' : 'hidden' }}
    >
      {children}
    </div>
  );
}
