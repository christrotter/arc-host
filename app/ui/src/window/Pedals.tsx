import { useLayoutEffect, useMemo, useRef, useState } from 'react';

import pedalsFile from '../../../../devices/arcpedals_mk2.json' with { type: 'json' };
import { Board } from '../board/Board.tsx';
import { type Device, geometry, sizeOf } from '../board/geometry.ts';
import { useStore } from '../context.ts';
import { boardsOf, nameOf } from '../store.ts';
import type { Look, Open } from '../types.ts';

const pedals = pedalsFile as Device;

/** The pedals, as big as there's room for. They're drawn flat until there's a model of them too. */
export function Pedals({ look, open, hasAll, onOpen }: { look: Look; open: Open | null; hasAll: boolean; onOpen(open: Open): void }) {
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const measure = () => setRoom({ width: box.current!.clientWidth, height: box.current!.clientHeight });
    const watch = new ResizeObserver(measure);
    watch.observe(box.current!);
    measure();
    return () => watch.disconnect();
  }, []);
  const [wide, high] = sizeOf(pedals);
  const width = Math.floor(Math.min(room.width, (room.height * wide) / high));
  const its = boardsOf(useStore()).find(({ product }) => product === 'pedals');
  const shapes = useMemo(() => (width > 0 ? geometry(pedals, width) : null), [width]);
  return (
    <div className="boards" ref={box}>
      {shapes && <Board title={its ? nameOf(its) : pedals.title} shapes={shapes} look={look} open={open} turn={0} hasAll={hasAll} onOpen={onOpen} />}
    </div>
  );
}
