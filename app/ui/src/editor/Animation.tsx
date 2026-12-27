import { useEffect, useRef } from 'react';

import type { Moves } from '../board/moves.ts';
import { useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import type { Row } from '../types.ts';

/** The animations that it can play, each with its colours going by. */
export function AnimationInput({ row, offers, title, onSet }: { row: Row; offers: string[]; title: string; onSet(name: string): void }) {
  const { about } = useStore();
  const { own, now } = row;
  if (offers.length === 0) return <p className="note">The keyboard has no animations yet.</p>;
  return (
    <div className="chips" role="radiogroup" aria-label={title}>
      {about?.animations.filter(({ name }) => offers.includes(name)).map(({ name, moves }) => (
        <Button
          key={name} role="radio" aria-checked={name === own} isOn={name === own}
          className={names({ below: own === null && name === now })} onClick={() => onSet(name)}
        >
          <Moving moves={moves} />
          {name}
        </Button>
      ))}
    </div>
  );
}

function Moving({ moves }: { moves: Moves | null }) {
  const swatch = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!moves || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const colours = [...moves.colours, moves.colours[0]!];
    const playing = swatch.current!.animate({ background: colours }, { duration: moves.period, iterations: Infinity });
    return () => playing.cancel();
  }, [moves]);
  return <span ref={swatch} className="moving" style={{ background: moves?.colours[0] }} />;
}
