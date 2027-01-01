// A trackball's speed, as an arc beside the ball.

import type { PointerEvent, ReactNode } from 'react';

import { useHere } from '../context.ts';
import type { Field, Row } from '../types.ts';

type Speed = Row & { input: { type: 'number'; least: number; most: number; step: number; unit: string } };

/** A ball's speed. Where it has two, the first is for what it does now, and the other is a row among the rest. */
export const isSpeed = (row: Row): row is Speed => row.input.type === 'number' && ['cpi', 'scrollCpi'].includes(row.path.at(-1)!);

/** From its slow end at the bottom to its fast one at the top, in degrees. */
const [SLOW, FAST] = [6, 81];
const point = (degrees: number) => {
  const a = (degrees * Math.PI) / 180;
  return [150 + 118 * Math.cos(a), 136 - 118 * Math.sin(a)].map((n) => n.toFixed(1)).join(' ');
};

/** `children` gets how fast the ball rolls, 0 to 1. */
export function Dial({ field, row, children }: { field: Field; row: Speed; children(roll: number): ReactNode }) {
  const { store } = useHere();
  const { least, most, step, unit } = row.input;
  const value = typeof row.now === 'number' ? row.now : least;
  // evenly for the eye: twice as fast is always as far along
  const along = Math.log(value / least) / Math.log(most / least);
  const set = (part: number) => {
    const now = Math.round((least * (most / least) ** Math.max(0, Math.min(1, part))) / step) * step;
    store.edit({ do: 'set', at: field.at, path: row.path, now: Math.max(least, Math.min(most, now)) }, `${JSON.stringify(field.at)} speed`);
  };
  const slide = (event: PointerEvent<SVGGElement>) => {
    if (event.type === 'pointermove' && !event.buttons) return;
    const box = event.currentTarget.ownerSVGElement!.getBoundingClientRect();
    const scale = box.width / 300;
    const degrees = (Math.atan2(136 - (event.clientY - box.top) / scale, (event.clientX - box.left) / scale - 150) * 180) / Math.PI;
    set((degrees - SLOW) / (FAST - SLOW));
  };
  const at = SLOW + (FAST - SLOW) * along;
  const isOff = field.rows.some(({ path, now }) => path.at(-1) === 'mode' && now === 'off');
  return (
    <div className="dial">
      <div className="ball">
        {children(isOff ? 0 : along)}
        <svg viewBox="0 0 300 170" aria-hidden="true">
          <g
            onPointerDown={(event) => (event.currentTarget.setPointerCapture(event.pointerId), slide(event))} onPointerMove={slide}
            onPointerUp={store.endStroke}
          >
            <path className="wide" d={`M${point(SLOW)} A118 118 0 0 0 ${point(FAST)}`} />
            <path className="track" d={`M${point(SLOW)} A118 118 0 0 0 ${point(FAST)}`} />
            <path className="done" d={`M${point(SLOW)} A118 118 0 0 0 ${point(at)}`} />
            <circle cx={point(at).split(' ')[0]} cy={point(at).split(' ')[1]} r="7" />
          </g>
        </svg>
      </div>
      <label className="speed">
        {row.title}
        <b>{row.now === null ? row.words : value.toLocaleString('en')} <small>{unit}</small></b>
        {row.own === null && <small>{row.from ? `from ${row.from}` : 'Default'}</small>}
        <input
          type="range" aria-label={row.title} min={0} max={100} value={Math.round(along * 100)} onChange={({ target }) => set(Number(target.value) / 100)}
          onPointerUp={store.endStroke} onBlur={store.endStroke} className={row.own === null ? 'below' : ''}
        />
        {row.clear !== null && (
          <button type="button" className="button small" title={row.clear} onClick={() => store.edit({ do: 'set', at: field.at, path: row.path, now: null })}>
            Clear setting
          </button>
        )}
      </label>
    </div>
  );
}
