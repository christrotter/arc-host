// The one list of layers: the keyboard's own from the bottom up, then those for apps.

import { useState } from 'react';

import { AppPicker } from '../apps/AppPicker.tsx';
import { Picture } from '../apps/Picture.tsx';
import { useNames } from '../apps/useApps.ts';
import { useHere, useStore } from '../context.ts';
import { Button, Popover } from '../controls.tsx';
import type { LayerRow } from '../types.ts';
import { Bad, Item, Side, Swatch } from './Side.tsx';

export function Layers() {
  const { store } = useHere();
  const { page, layer, status, board } = useStore();
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const layers = page?.layers ?? [];
  const own = layers.filter(({ matches }) => !matches);
  const apps = layers.filter(({ matches }) => matches);
  /** the app layer that's on right now */
  const live = status?.boards.find(({ id }) => id === board?.id)?.appLayer;

  const row = (one: LayerRow) => (
    <Row key={one.name} layer={one} isOn={one.name === page?.layer} isLive={one.name === live} onShow={() => store.show(one.name)} />
  );
  const list = (
    <Side
      label="Layers" on={layer}
      foot={(
        <Button disabled={!page} isOn={!!anchor} onClick={(event) => setAnchor(event.currentTarget.getBoundingClientRect())}>
          Add app layer
        </Button>
      )}
    >
      {own.length > 0 && <h2>Layers</h2>}
      {own.map(row)}
      {page && <h2>App layers</h2>}
      {apps.map(row)}
      {page && apps.length === 0 && <p className="none">No app layers.</p>}
    </Side>
  );
  return (
    <>
      {list}
      {anchor && (
        <Popover anchor={anchor} title="Add app layer" onClose={() => setAnchor(null)}>
          <header><h1>Add app layer<small>Active while the app is in front.</small></h1></header>
          <div className="body">
            <AppPicker
              onCancel={() => setAnchor(null)}
              onPick={({ match, name }) => {
                setAnchor(null);
                store.add(name, match);
              }}
            />
          </div>
        </Popover>
      )}
    </>
  );
}

/** When a layer is on. Only this computer knows what its apps are called. */
export function useWhen({ matches, words }: LayerRow): string {
  const names = useNames(matches ?? []);
  return names.length > 0 ? names.join(', ') : words;
}

function Row({ layer, isOn, isLive, onShow }: { layer: LayerRow; isOn: boolean; isLive: boolean; onShow(): void }) {
  const { name, title, colour, matches, isEdited, hasProblem } = layer;
  return (
    <Item
      id={name} title={title} words={useWhen(layer)} isOn={isOn} isEdited={isEdited} onShow={onShow}
      picture={matches ? <Picture match={matches[0] ?? {}} /> : <Swatch colour={colour} />}
      signs={(
        <>
          {hasProblem && <Bad title="Problem on this layer" />}
          {isLive && <b className="sign live" title="Active">on</b>}
        </>
      )}
    />
  );
}
