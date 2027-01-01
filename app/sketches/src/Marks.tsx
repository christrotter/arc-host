// The marks on the keys. The keyboard looks like the real one, so there are few, and each is explained where it's seen.

import { useEffect, useRef } from 'react';

import { names } from '../../ui/src/controls.tsx';
import type { Mark } from './data.ts';
import { theKeyboard as theScene } from '../../ui/src/model/keyboard.ts';

export const WORDS: Record<Mark, string> = { problem: 'Problem', unsaved: 'Unsaved', changed: 'Not the default', haptic: 'Own haptic' };
const ALL: Mark[] = ['problem', 'unsaved', 'changed', 'haptic'];

function Icon({ mark }: { mark: Mark }) {
  return (
    <svg className={`mark ${mark}`} viewBox="0 0 12 12" aria-hidden="true">
      {mark === 'problem' && <><path d="M6 0.8 11.6 11H0.4Z" /><path className="sign" d="M6 4.4V7.2M6 9V9.2" /></>}
      {mark === 'unsaved' && <circle cx="6" cy="6" r="4.4" />}
      {mark === 'changed' && <path d="M6 1 11 6 6 11 1 6Z" />}
      {mark === 'haptic' && <path className="wave" d="M1 6Q2.7 1 4.3 6T7.7 6T11 6" />}
    </svg>
  );
}

/** `of` has the marks of each part that has some. */
export function Marks({ of }: { of: Record<string, Mark[]> }) {
  const box = useRef<HTMLDivElement>(null);
  const parts = Object.entries(of).filter(([, marks]) => marks.length);
  useEffect(() => theScene().follow(() => {
    for (const one of box.current!.querySelectorAll<HTMLElement>('[data-on]')) {
      const at = theScene().spot(one.dataset.on!);
      one.style.visibility = at ? 'visible' : 'hidden';
      if (at) one.style.translate = `${at[0].toFixed(1)}px ${at[1].toFixed(1)}px`;
    }
  }), [parts.map(([part]) => part).join()]);
  return (
    <div className="marks" ref={box}>
      {parts.map(([part, marks]) => <span key={part} data-on={part}>{ALL.filter((one) => marks.includes(one)).map((one) => <Icon key={one} mark={one} />)}</span>)}
    </div>
  );
}

/** What the marks that are there mean. */
export function Key({ of }: { of: Record<string, Mark[]> }) {
  const count = (mark: Mark) => Object.values(of).filter((marks) => marks.includes(mark)).length;
  const there = ALL.filter(count);
  return there.length > 0 && (
    <ul className="marks-key" aria-label="Marks">{there.map((mark) => <li key={mark}><Icon mark={mark} /> {WORDS[mark]} <small>{count(mark)}</small></li>)}</ul>
  );
}

export const Said = ({ marks }: { marks: Mark[] }) => ALL.filter((one) => marks.includes(one)).map((one) => <span key={one} className={names({ said: true })}><Icon mark={one} /> {WORDS[one]}</span>);
