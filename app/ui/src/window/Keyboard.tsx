import { useCallback, useLayoutEffect, useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button } from '../controls.tsx';
import { Editor } from '../editor/Editor.tsx';
import type { LayerRow, Look, Open } from '../types.ts';
import { Boards } from './Boards.tsx';
import { useWhen } from './Layers.tsx';
import type { Worn } from './useTheme.ts';

/** A layer on the boards, and the editor for what's open on it. */
export function Keyboard({ page, layer, worn }: { page: Look; layer: LayerRow; worn: Worn }) {
  const { store } = useHere();
  const { open } = useStore();
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  /** the leds of an encoder that are on show */
  const [turn, setTurn] = useState(0);
  const layerButton = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => store.openEditor(null), [store]);

  useLayoutEffect(() => {
    setTurn(0);
    if (open === 'layer') setAnchor(layerButton.current!.getBoundingClientRect());
  }, [open]);

  const wordsOf = (what: Exclude<Open, 'layer'>) =>
    'part' in what ? page.parts[what.part]?.words : page.balls[what.ball === 'left' ? 0 : 1].words;
  return (
    <main className="main">
      <header>
        <h1>{page.title}</h1>
        <When layer={layer} />
        <Button ref={layerButton} isOn={open === 'layer'} onClick={() => store.openEditor(open === 'layer' ? null : 'layer')}>
          The layer’s settings
        </Button>
      </header>
      <Boards look={page} worn={worn} open={open} turn={turn} onOpen={store.openEditor} onAnchor={setAnchor} />
      {open && page.editor && anchor && (
        <Editor
          key={`${page.layer} ${JSON.stringify(open)}`} editor={page.editor} open={open} anchor={anchor}
          words={open === 'layer' ? null : wordsOf(open) ?? null} onTurn={setTurn} onClose={close}
        />
      )}
    </main>
  );
}

const When = ({ layer }: { layer: LayerRow }) => {
  const words = useWhen(layer);
  return <span className="when">{layer.matches ? `While in front: ${words}` : words}</span>;
};
