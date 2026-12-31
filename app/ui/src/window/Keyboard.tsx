import { useCallback, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Segments, names } from '../controls.tsx';
import { Editor } from '../editor/Editor.tsx';
import { type Legends, Model } from '../model/Model.tsx';
import type { LayerRow, Look } from '../types.ts';
import { Changes } from './Changes.tsx';
import { Layers, useWhen } from './Layers.tsx';
import { Pedals } from './Pedals.tsx';

/** How this computer shows the keyboard. It's no setting of the keyboard's, so nothing's saved to that. */
const KEPT = 'keyboard view';
interface View {
  legends: Legends;
  hasPalm: boolean;
}

function useView() {
  const [view, setView] = useState<View>(() => {
    const first: View = { legends: 'printed', hasPalm: true };
    try {
      return { ...first, ...(JSON.parse(localStorage.getItem(KEPT) ?? '{}') as Partial<View>) };
    } catch {
      return first;
    }
  });
  const set = (some: Partial<View>) => {
    const next = { ...view, ...some };
    setView(next);
    localStorage.setItem(KEPT, JSON.stringify(next));
  };
  return [view, set] as const;
}

/** A layer on the keyboard and the pedals. What's opened on it takes their place, with the list's. */
export function Keyboard({ page, layer }: { page: Look; layer: LayerRow }) {
  const { store } = useHere();
  const { open } = useStore();
  const [{ legends, hasPalm }, setView] = useView();
  const close = useCallback(() => store.openEditor(null), [store]);
  const isEditing = !!open && !!page.editor;
  return (
    <>
      <Changes
        left={<><h1>{page.title}</h1><When layer={layer} /></>}
        right={!isEditing && (
          <>
            <label className="check"><input type="checkbox" checked={hasPalm} onChange={() => setView({ hasPalm: !hasPalm })} /> Palm rests</label>
            <Segments
              label="Keycaps" options={[{ value: 'printed' as Legends, title: 'As printed' }, { value: 'assigned' as Legends, title: 'What they do' }]}
              on={legends} onPick={(value) => setView({ legends: value })}
            />
            <Button onClick={() => store.openEditor('layer')}>Layer settings</Button>
          </>
        )}
      />
      <Layers />
      <main className={names({ main: true, devices: true })} inert={isEditing}>
        <Model look={page} legends={legends} hasPalm={hasPalm} isAway={isEditing} onOpen={store.openEditor} />
        <Pedals look={page} open={open} hasAll={legends === 'assigned'} onOpen={store.openEditor} />
      </main>
      {isEditing && <Editor key={page.layer} page={page} editor={page.editor!} open={open} legends={legends} onClose={close} />}
    </>
  );
}

const When = ({ layer }: { layer: LayerRow }) => {
  const words = useWhen(layer);
  return <span className="when">{layer.matches ? `Active in: ${words}` : words}</span>;
};
