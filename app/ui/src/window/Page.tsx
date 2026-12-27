// What a page is made of that isn't the boards: its title and how things are, then blocks under each other.

import type { ReactNode } from 'react';

import { names } from '../controls.tsx';
import type { Condition } from './conditions.ts';

export const State = ({ words, kind }: Condition) => <span className={names({ state: true, [kind]: kind })}>{words}</span>;

interface PageProps {
  title: string;
  state?: Condition;
  /** at the right of the title */
  more?: ReactNode;
  /** there's no list at its left */
  isWhole?: boolean;
  /** it has graphs, which show more the wider they are */
  isWide?: boolean;
  children: ReactNode;
}

export function Page({ title, state, more, isWhole, isWide, children }: PageProps) {
  const header = (
    <header>
      <h1>{title}</h1>
      {state && <State {...state} />}
      <span className="grow" />
      {more}
    </header>
  );
  return (
    <main className={names({ main: true, whole: isWhole })}>
      {!isWhole && header}
      <div className="scrolled"><div className={names({ narrow: true, wide: isWide })}>{isWhole && header}{children}</div></div>
    </main>
  );
}

interface BlockProps {
  title: string;
  words?: string | null;
  /** at the right of the title */
  more?: ReactNode;
  children?: ReactNode;
}

export function Block({ title, words, more, children }: BlockProps) {
  return (
    <section className="block" aria-label={title}>
      <header>
        <h2>{title}</h2>
        <span className="note">{words}</span>
        {more}
      </header>
      {children}
    </section>
  );
}
