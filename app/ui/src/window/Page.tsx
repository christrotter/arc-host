// What a page is made of that isn't the boards: a line with its tabs or its title, then boxes under each other.

import type { ReactNode } from 'react';

import { Segments, names } from '../controls.tsx';
import type { Condition } from './conditions.ts';

export const State = ({ words, kind }: Condition) => <span className={names({ state: true, [kind]: kind })}>{words}</span>;

interface PageProps {
  title?: string;
  /** in place of the title, for a page that has several */
  tabs?: ReactNode;
  state?: Condition;
  /** at the right of the title */
  more?: ReactNode;
  /** there's no list at its left */
  isWhole?: boolean;
  /** it has graphs, which show more the wider they are */
  isWide?: boolean;
  children: ReactNode;
}

export function Page({ title, tabs, state, more, isWhole, isWide, children }: PageProps) {
  return (
    <main className={names({ main: true, whole: isWhole })}>
      <header>
        {title && <h1>{title}</h1>}
        {tabs}
        {state && <State {...state} />}
        <span className="grow" />
        {more}
      </header>
      <div className="scrolled"><div className={names({ things: true, wide: isWide })}>{children}</div></div>
    </main>
  );
}

interface TabsProps<T> {
  all: T[];
  on: T;
  onPick(tab: T): void;
}

/** A page's own tabs. */
export function Tabs<T extends string>({ all, on, onPick }: TabsProps<T>) {
  return <Segments isTabs label="Tabs" options={all.map((value) => ({ value, title: value }))} on={on} onPick={onPick} />;
}

interface BlockProps {
  title: string;
  /** how it is now, or what it's set to */
  words?: ReactNode;
  /** at the right of the title */
  more?: ReactNode;
  children?: ReactNode;
}

export function Block({ title, words, more, children }: BlockProps) {
  return (
    <section className="box" aria-label={title}>
      <header>
        <h2>{title}</h2>
        {words && <span className="note">{words}</span>}
        {more && <span className="grow" />}
        {more}
      </header>
      {children}
    </section>
  );
}
