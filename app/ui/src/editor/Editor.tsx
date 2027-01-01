// What's open on the page of the keyboard: it fills the window, with the part itself in the middle and what can be set on it at
// both sides. The core says what there is and in which column it goes.

import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react';

import { AppPicker } from '../apps/AppPicker.tsx';
import { useHere, useStore } from '../context.ts';
import { Button, Segments, names } from '../controls.tsx';
import { Close, type Legends, inScene } from '../model/Model.tsx';
import type { Editor as Shown, Look, Open } from '../types.ts';
import { Pedals } from '../window/Pedals.tsx';
import { Dial, isSpeed } from './Dial.tsx';
import { Remove, Reset, Sections } from './Fields.tsx';
import { TapSpot } from './Keycode.tsx';

interface Props {
  page: Look;
  editor: Shown;
  open: Open;
  legends: Legends;
  onClose(): void;
}

const partOf = (open: Open) => (open === 'layer' ? 'R_LAYER' : inScene('part' in open ? open.part : open.ball));

/** The colours of a wing's logo and of what's round it are two parts for the core, and one thing to look at. */
const PANEL = /_PANEL_(LOGO|SURROUND)$/;

export function Editor({ page, editor, open, legends, onClose }: Props) {
  const { store } = useHere();
  const { chosen } = useStore();
  /** which way an encoder turns while its settings are pointed at: 1 is left, as its leds are listed */
  const [turn, setTurn] = useState(0);
  const [spot, setSpot] = useState<HTMLElement | null>(null);
  const sheet = useRef<HTMLDivElement>(null);
  const name = open === 'layer' ? null : 'part' in open ? open.part : open.ball;
  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      // a menu that's open goes first
      if (event.key === 'Escape' && !event.defaultPrevented && !document.querySelector('.popover')) onClose();
    };
    window.addEventListener('keydown', pressed);
    return () => window.removeEventListener('keydown', pressed);
  }, [onClose]);
  // whoever came with the keyboard goes on in here
  useEffect(() => {
    if (!sheet.current?.contains(document.activeElement)) sheet.current?.focus();
  }, [name]);

  /** how many are edited together, if it's more than this one */
  const several = name && chosen.length > 1 && chosen.includes(name) ? chosen.length : 0;
  const column = (which: string) => editor.sections.filter((section) => section.column === which);
  const [left, right] = [column('left'), column('right')];
  // the ones that a page without pictures would have in a row are in the middle too
  const middle = editor.sections.filter((section) => !left.includes(section) && !right.includes(section));
  const isBall = open !== 'layer' && 'ball' in open;
  const isPedal = !!name?.startsWith('PEDAL');
  const about = name && (isBall ? page.balls[name === 'left' ? 0 : 1] : page.parts[name]);
  const turns = !!name && (page.parts[name]?.leds.length ?? 0) > 1;
  const key = left.length === 1 && !turns ? left[0]!.tabs[0]?.fields[0]?.rows.find(({ input }) => input.type === 'keycode') : undefined;
  const speed = useMemo(() => {
    if (!isBall) return null;
    for (const { tabs } of editor.sections) for (const { fields } of tabs) for (const field of fields) {
      const row = field.rows.find(isSpeed);
      if (row) return { field, row };
    }
    return null;
  }, [editor, isBall]);

  const picture = <Close look={page} part={partOf(open)} legends={legends} turn={turn} onTurn={setTurn} onPick={(part) => {
    // an arrow opens the list of what that turn does
    const side = part === 'turn-left' ? 'left' : part === 'turn-right' ? 'right' : null;
    if (side) sheet.current?.querySelector<HTMLElement>(`.column.${side} [data-fold][aria-expanded="false"]`)?.click();
    else store.openEditor({ part });
  }} />;
  const side = (which: 'left' | 'right', sections: Shown['sections'], more?: ReactNode) => sections.length > 0 && (
    <div
      className={names({ column: true, [which]: true, turning: turn === (which === 'left' ? 1 : 2) })}
      {...(turns && {
        onPointerEnter: () => setTurn(which === 'left' ? 1 : 2), onPointerLeave: () => setTurn(0),
      })}
    >
      <Sections editor={{ sections }} isFolded={turns} />
      {more}
    </div>
  );
  return (
    <div
      className={names({ sheet: true, 'no-sides': !left.length && !right.length, ball: isBall })} role="dialog" aria-label={editor.title}
      tabIndex={-1} ref={sheet}
    >
      <header>
        <span className="grow" />
        <h1>
          {several ? `${several} keys` : key ? key.words : editor.title}
          <small>{several ? `Changes apply to all ${several}. Showing ${editor.title} · ${page.title}` : open === 'layer' ? 'Layer settings' : key ? `${editor.title} · ${page.title}` : `${page.title} layer${about ? `: ${about.words}` : ''}`}</small>
        </h1>
        <span className="grow">
          <Reset editor={editor} />
          <Button look="plain" aria-label="Close" title="Close (Esc)" onClick={onClose}>✕</Button>
        </span>
      </header>
      <TapSpot value={spot}>
        {side('left', left, open === 'layer' && (
          <>
            <Copy onDone={onClose} />
            <Remove editor={editor} onDone={onClose} />
          </>
        ))}
        <div className="column middle">
          {name && PANEL.test(name) && <Halves page={page} name={name} />}
          <Sections editor={{ sections: middle }} {...(speed && { only: (row) => row !== speed.row })} />
          <div className="tap-hold" ref={setSpot} />
          {speed
            ? <Dial field={speed.field} row={speed.row}>{(roll) => <Close look={page} part={partOf(open)} legends={legends} turn={0} roll={roll} isBare />}</Dial>
            : <div className="stage">{isPedal ? <Pedals hasAll={legends === 'assigned'} look={page} open={open} onOpen={store.openEditor} /> : picture}</div>}
        </div>
        {side('right', right)}
      </TapSpot>
    </div>
  );
}

function Halves({ page, name }: { page: Look; name: string }) {
  const { store } = useHere();
  const both = ['LOGO', 'SURROUND'].map((which) => name.replace(PANEL, `_PANEL_${which}`));
  return (
    <Segments
      label="Which part of it" on={name} options={both.map((value) => ({ value, title: page.parts[value]?.title ?? value }))}
      onPick={(part) => store.openEditor({ part })}
    />
  );
}

/** Another app's layer that starts as this one is. */
function Copy({ onDone }: { onDone(): void }) {
  const { store } = useHere();
  const { layer } = useStore();
  const [isOpen, setOpen] = useState(false);
  return (
    <section className="section">
      {isOpen ? (
        <>
          <h2>Copy to</h2>
          <AppPicker
            onCancel={() => setOpen(false)}
            onPick={({ match, name }) => {
              onDone();
              store.add(name, match, layer);
            }}
          />
        </>
      ) : (
        <Button isSmall onClick={() => setOpen(true)}>Copy to another app...</Button>
      )}
    </section>
  );
}
