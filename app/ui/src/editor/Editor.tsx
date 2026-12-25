import { useState } from 'react';

import { AppPicker } from '../apps/AppPicker.tsx';
import { useHere, useStore } from '../context.ts';
import { Button, Popover } from '../controls.tsx';
import type { Editor as Shown, Open } from '../types.ts';
import { Remove, Reset, Sections } from './Fields.tsx';

interface Props {
  editor: Shown;
  open: Open;
  anchor: DOMRect;
  /** what the part does, in a line */
  words: string | null;
  onTurn(turn: number): void;
  onClose(): void;
}

/** The box beside what's open on the board: a part, a trackball or the layer. */
export function Editor({ editor, open, anchor, words, onTurn, onClose }: Props) {
  const { page } = useStore();
  return (
    <Popover anchor={anchor} title={editor.title} spares="[data-part], .foot" onClose={onClose}>
      <header>
        <h1>
          {editor.title}
          <small>{open === 'layer' ? 'The layer itself' : `On ${page?.title}${words ? `: ${words}` : ''}`}</small>
        </h1>
        <Reset editor={editor} />
      </header>
      <div className="body">
        <Sections editor={editor} onTab={(section, tab) => section === 'Leds' && onTurn(tab)} />
        {open === 'layer' && <Copy onDone={onClose} />}
        <Remove editor={editor} onDone={onClose} />
      </div>
    </Popover>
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
          <h2>A copy for</h2>
          <AppPicker
            onCancel={() => setOpen(false)}
            onPick={({ match, name }) => {
              onDone();
              store.add(name, match, layer);
            }}
          />
        </>
      ) : (
        <Button isSmall title="A new layer that starts with all of this" onClick={() => setOpen(true)}>Copy it for another app…</Button>
      )}
    </section>
  );
}
