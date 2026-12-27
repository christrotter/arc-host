import { useLayoutEffect, useMemo, useRef, useState } from 'react';

import keyboardFile from '../../../../devices/arcboard_mk22.json' with { type: 'json' };
import pedalsFile from '../../../../devices/arcpedals_mk2.json' with { type: 'json' };
import { Board } from '../board/Board.tsx';
import { type Device, PEDALS_SHARE, artPixel, geometry, sizeOf } from '../board/geometry.ts';
import type { Look, Open } from '../types.ts';
import type { Worn } from './useTheme.ts';

const [keyboard, pedals] = [keyboardFile as Device, pedalsFile as Device];

/** Between the two, and how small the keyboard gets before the window scrolls, in points. */
const GAP = 14;
const LEAST = 480;

interface Props {
  look: Look;
  worn: Worn;
  open: Open | null;
  turn: number;
  onOpen(open: Open): void;
  onAnchor(anchor: DOMRect): void;
}

/** The keyboard and the pedals under it, as big as there's room for. */
export function Boards({ look, worn, ...more }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const measure = () => setRoom({ width: box.current!.clientWidth, height: box.current!.clientHeight });
    const watch = new ResizeObserver(measure);
    watch.observe(box.current!);
    measure();
    return () => watch.disconnect();
  }, []);

  const tall = ([width, height]: [number, number]) => height / width;
  const both = tall(sizeOf(keyboard)) + PEDALS_SHARE * tall(sizeOf(pedals));
  const width = Math.floor(Math.max(LEAST, Math.min(room.width, (room.height - GAP) / both)));
  const { board: { pixels, legend }, trim } = worn.theme;
  const shapes = useMemo(() => {
    const art = pixels ? artPixel(keyboard, width, window.devicePixelRatio) : null;
    return [geometry(keyboard, width, art, legend), geometry(pedals, width * PEDALS_SHARE, art, legend)] as const;
  }, [width, pixels, legend]);
  const board = (device: Device, i: 0 | 1) => (
    <Board title={device.title} shapes={shapes[i]} look={look} font={worn.font} room={room} trim={i === 0 ? trim.keyboard : trim.pedals} {...more} />
  );
  return (
    <div className="boards" ref={box}>
      {room.width > 0 && board(keyboard, 0)}
      {room.width > 0 && board(pedals, 1)}
    </div>
  );
}
