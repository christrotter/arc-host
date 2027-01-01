// The list at the window's left. Every page has one.

import { type CSSProperties, type ReactNode, useEffect, useRef } from 'react';

import { names } from '../controls.tsx';

interface SideProps {
  label: string;
  /** what's on show, to keep it in sight */
  on: string | null;
  /** over the list, and under it */
  head?: ReactNode;
  foot?: ReactNode;
  children: ReactNode;
}

export function Side({ label, on, head, foot, children }: SideProps) {
  const list = useRef<HTMLDivElement>(null);
  // one that was picked some other way, such as from the menu bar, may be out of sight
  useEffect(() => {
    list.current?.querySelector('.item.on')?.scrollIntoView({ block: 'nearest' });
  }, [on]);
  return (
    <nav
      className="side" aria-label={label}
      onKeyDown={(event) => {
        const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
        if (!step || event.defaultPrevented) return;
        event.preventDefault();
        const all = [...list.current!.querySelectorAll<HTMLElement>('.item')];
        const next = all[all.findIndex((one) => one.matches('.on')) + step];
        next?.click();
        // a field over the list keeps the keyboard
        if (list.current!.contains(event.target as Element)) next?.focus();
      }}
    >
      {head && <div className="head">{head}</div>}
      <div className="list" ref={list} tabIndex={on === null ? 0 : -1}>{children}</div>
      {foot && <div className="end">{foot}</div>}
    </nav>
  );
}

interface ItemProps {
  id: string;
  title: string;
  words: string;
  isOn: boolean;
  isEdited?: boolean;
  picture?: ReactNode;
  signs?: ReactNode;
  onShow(): void;
  /** a click with the other button, with where it was */
  onMenu?(at: DOMRect): void;
}

export function Item({ id, title, words, isOn, isEdited, picture, signs, onShow, onMenu }: ItemProps) {
  return (
    <button
      type="button" className={names({ item: true, on: isOn, bare: !picture })} data-item={id} aria-current={isOn}
      tabIndex={isOn ? 0 : -1} title={words} onClick={onShow}
      onContextMenu={onMenu && (({ clientX, clientY }) => onMenu(new DOMRect(clientX, clientY, 0, 0)))}
    >
      {picture}
      <span className={names({ title: true, edited: isEdited })}>{title}</span>
      <span className="signs">{signs}</span>
      <span className="words">{words}</span>
    </button>
  );
}

/** A led's colour, or an empty box. */
export const Swatch = ({ colour }: { colour: string | null }) => (
  <span className="picture colour" style={{ '--led': colour ?? undefined } as CSSProperties} />
);

export const Bad = ({ title }: { title: string }) => <b className="sign bad" title={title}>!</b>;
