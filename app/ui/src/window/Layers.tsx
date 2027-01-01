// The one list of layers: the keyboard's own from the bottom up, then those for apps.

import { useCallback, useState } from 'react';

import { AppPicker } from '../apps/AppPicker.tsx';
import { Picture } from '../apps/Picture.tsx';
import { useNames } from '../apps/useApps.ts';
import { useHere, useStore } from '../context.ts';
import { Button, Popover, Text } from '../controls.tsx';
import type { LayerRow } from '../types.ts';
import { Bad, Item, Side, Swatch } from './Side.tsx';

export function Layers() {
  const { store } = useHere();
  const { page, layer, status, board } = useStore();
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const [menu, setMenu] = useState<{ layer: LayerRow; at: DOMRect } | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
  const layers = page?.layers ?? [];
  const own = layers.filter(({ matches }) => !matches);
  const apps = layers.filter(({ matches }) => matches);
  /** the app layer that's on right now */
  const live = status?.boards.find(({ id }) => id === board?.id)?.appLayer;

  const row = (one: LayerRow) => (
    <Row key={one.name} layer={one} isOn={one.name === page?.layer} isLive={one.name === live} onShow={() => store.show(one.name)} onMenu={(at) => setMenu({ layer: one, at })} />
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
      {menu && <LayerMenu key={`${menu.layer.name} ${menu.at.x} ${menu.at.y}`} layer={menu.layer} at={menu.at} onClose={closeMenu} />}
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

/**
 * What can be done with a whole layer. Its new name is the one on the keyboard's screen, which the app calls it by too. The
 * keyboard's own can't be deleted: they're part of its firmware.
 */
function LayerMenu({ layer: { name, title, matches }, at, onClose }: { layer: LayerRow; at: DOMRect; onClose(): void }) {
  const { store } = useHere();
  const [step, setStep] = useState<'menu' | 'rename' | 'copy'>('menu');
  const [typed, setTyped] = useState(title);
  const rename = () => {
    const to = typed.trim();
    onClose();
    if (to !== title) store.edit({ do: 'set', at: { layer: name, field: 'label' }, now: to || null });
  };
  return (
    <Popover anchor={at} title={title} isUnder onClose={onClose}>
      {step !== 'menu' && <header><h1>{step === 'rename' ? `Rename ${title}` : `Copy ${title} to`}</h1></header>}
      <div className={step === 'menu' ? 'body choices menu' : 'body'}>
        {step === 'menu' && (
          <>
            <button type="button" className="choice" autoFocus onClick={() => setStep('rename')}>Rename...</button>
            <button type="button" className="choice" onClick={() => setStep('copy')}>Copy to another app...</button>
            {matches && <button type="button" className="choice bad" onClick={() => (onClose(), store.edit({ do: 'remove', at: { layer: name } }))}>Delete layer</button>}
          </>
        )}
        {step === 'rename' && (
          <div className="line-up">
            <Text value={typed} autoFocus aria-label="Name" onType={setTyped} onKeyDown={(event) => event.key === 'Enter' && (event.preventDefault(), rename())} />
            <Button isSmall onClick={rename}>Rename</Button>
          </div>
        )}
        {step === 'copy' && (
          <AppPicker
            onCancel={onClose}
            onPick={({ match, name: app }) => {
              onClose();
              store.add(app, match, name);
            }}
          />
        )}
      </div>
    </Popover>
  );
}

/** When a layer is on. Only this computer knows what its apps are called. */
export function useWhen({ matches, words }: LayerRow): string {
  const names = useNames(matches ?? []);
  return names.length > 0 ? names.join(', ') : words;
}

function Row({ layer, isOn, isLive, onShow, onMenu }: { layer: LayerRow; isOn: boolean; isLive: boolean; onShow(): void; onMenu(at: DOMRect): void }) {
  const { name, title, colour, matches, isEdited, hasProblem } = layer;
  return (
    <Item
      id={name} title={title} words={useWhen(layer)} isOn={isOn} isEdited={isEdited} onShow={onShow} onMenu={onMenu}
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
