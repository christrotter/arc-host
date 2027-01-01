import { useEffect, useMemo, useRef } from 'react';

import { still } from '../../ui/src/model/lights.ts';
import { theKeyboard as theScene } from '../../ui/src/model/keyboard.ts';
import type { Holder, View } from '../../ui/src/model/scene.ts';
import { type Look, shownAs } from './looks.ts';

interface Props extends Omit<View, 'looks' | 'fins'> {
  looks: Record<string, Look>;
  fins?: (string | null)[];
  label: string;
  /** for a picture that parts can be picked in */
  onPick?(part: string): void;
  onHover?(part: string | null, x: number, y: number): void;
  /** the same for the printed pieces */
  isPieces?: boolean;
}

/** The keyboard in 3D. There's one of it, which goes to whichever of these came last. */
export function Picture({ label, onPick, onHover, isPieces, looks, fins, screen = 'QWERTY', ...more }: Props) {
  const shown = useMemo(() => shownAs(looks), [looks]);
  const view: View = { ...more, looks: shown, screen, scans: 2150, ...(fins && { fins: fins.map((one) => (one ? still(one) : null)) }) } as View;
  const box = useRef<HTMLDivElement>(null);
  const holder = useRef<Holder | null>(null);
  const pressed = useRef<[number, number]>([0, 0]);
  const at = ({ clientX, clientY }: { clientX: number; clientY: number }) => (isPieces ? theScene().pieceAt(clientX, clientY) : theScene().at(clientX, clientY));
  const first = useRef(view);
  useEffect(() => {
    const own: Holder = { box: box.current!, view: first.current };
    holder.current = own;
    theScene().enter(own);
    return () => theScene().leave(own);
  }, []);
  useEffect(() => {
    if (!holder.current) return;
    holder.current.view = view;
    theScene().changed(holder.current);
  });
  useEffect(() => {
    if (!view.isLoose) return;
    const own = box.current!;
    // React's own can't keep the page from scrolling
    const wheel = (event: WheelEvent) => (event.preventDefault(), theScene().zoom(event.deltaY));
    own.addEventListener('wheel', wheel, { passive: false });
    return () => own.removeEventListener('wheel', wheel);
  }, [view.isLoose]);
  return (
    <div
      ref={box} className="holder" role="img" aria-label={label}
      onPointerDown={({ clientX, clientY }) => (pressed.current = [clientX, clientY])}
      onPointerMove={(event) => {
        if (view.isLoose && event.buttons) return theScene().drag(event.movementX, event.movementY);
        if (!onPick && !onHover) return;
        const part = at(event);
        theScene().hover(part);
        onHover?.(part, event.clientX, event.clientY);
        event.currentTarget.style.cursor = part ? 'pointer' : '';
      }}
      onPointerLeave={() => {
        theScene().hover(null);
        onHover?.(null, 0, 0);
      }}
      onClick={(event) => {
        const [x, y] = pressed.current;
        const part = Math.hypot(event.clientX - x, event.clientY - y) < 5 && at(event);
        if (part) onPick?.(part);
      }}
    />
  );
}
