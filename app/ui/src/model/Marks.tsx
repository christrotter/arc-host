// The marks on the keys. The model looks like the real keyboard, so there are few, and each is explained where it's seen.

import { useEffect, useRef } from 'react';

import type { Ball, Look, Part } from '../types.ts';
import { theScene } from './scene.ts';

export type Mark = 'problem' | 'unsaved' | 'changed' | 'haptic';
const WORDS: Record<Mark, string> = { problem: 'Problem', unsaved: 'Unsaved', changed: 'Not the default', haptic: 'Own haptic' };
const ALL = Object.keys(WORDS) as Mark[];

/** The quiet ones are for whoever looks at what the keys do. */
export function marksAt(about: Part | Ball, hasAll: boolean): Mark[] {
  const { hasProblem = false, hasHaptic = false } = about as Partial<Part>;
  const is = { problem: hasProblem, unsaved: about.isEdited, changed: about.isChanged, haptic: hasHaptic };
  return ALL.filter((mark) => is[mark] && (hasAll || mark === 'problem' || mark === 'unsaved'));
}

/** Each part's, by the scene's name for it. The pedals draw theirs themselves (`board/`), but they count too. */
export function marksOf(look: Look, hasAll: boolean): Record<string, Mark[]> {
  const all: Record<string, Mark[]> = {};
  const add = (part: string, about: Part | Ball) => {
    const marks = marksAt(about, hasAll);
    if (marks.length) all[part] = ALL.filter((mark) => marks.includes(mark) || all[part]?.includes(mark));
  };
  for (const [name, part] of Object.entries(look.parts)) add(name.replace(/_PANEL_.*/, '_PANEL'), part);
  look.balls.forEach((ball, i) => add(i ? 'R_ball' : 'L_ball', ball));
  return all;
}

/** `at` is where it goes in another drawing. */
export function Icon({ mark, at }: { mark: Mark; at?: [number, number] }) {
  return (
    <svg className={`mark ${mark}`} {...(at && { x: at[0], y: at[1], width: 12, height: 12 })} viewBox="0 0 12 12" aria-hidden="true">
      {mark === 'problem' && <><path d="M6 0.8 11.6 11H0.4Z" /><path className="sign" d="M6 4.4V7.2M6 9V9.2" /></>}
      {mark === 'unsaved' && <circle cx="6" cy="6" r="4.4" />}
      {mark === 'changed' && <path d="M6 1 11 6 6 11 1 6Z" />}
      {mark === 'haptic' && <path className="wave" d="M1 6Q2.7 1 4.3 6T7.7 6T11 6" />}
    </svg>
  );
}

/** They stay on their parts, and what those that are there mean is at the lower left. */
export function Marks({ of }: { of: Record<string, Mark[]> }) {
  const box = useRef<HTMLDivElement>(null);
  const parts = Object.entries(of);
  useEffect(() => {
    let at = -1;
    return theScene().follow(() => {
      if (at === theScene().moved || !box.current) return;
      at = theScene().moved;
      for (const one of box.current.querySelectorAll<HTMLElement>('[data-on]')) {
        const spot = theScene().spot(one.dataset.on!);
        one.style.visibility = spot ? 'visible' : 'hidden';
        if (spot) one.style.translate = `${spot[0].toFixed(1)}px ${spot[1].toFixed(1)}px`;
      }
    });
  }, [parts.map(([part]) => part).join()]);
  const count = (mark: Mark) => parts.filter(([, marks]) => marks.includes(mark)).length;
  const there = ALL.filter(count);
  return (
    <div className="marks" ref={box}>
      {parts.filter(([part]) => !part.startsWith('PEDAL')).map(([part, marks]) => <span key={part} data-on={part}>{marks.map((mark) => <Icon key={mark} mark={mark} />)}</span>)}
      {there.length > 0 && <ul aria-label="Marks">{there.map((mark) => <li key={mark}><Icon mark={mark} /> {WORDS[mark]} <small>{count(mark)}</small></li>)}</ul>}
    </div>
  );
}

/** The same in words, for one part. */
export const Said = ({ about }: { about: Part | Ball }) => marksAt(about, true).map((mark) => <span key={mark} className="said-mark"><Icon mark={mark} /> {WORDS[mark]}</span>);
