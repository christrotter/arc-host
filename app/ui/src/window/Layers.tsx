// The one list of layers: the keyboard's own from the bottom up, then those for apps.

import { useEffect, useRef, useState } from 'react';

import { AppPicker } from '../apps/AppPicker.tsx';
import { Picture } from '../apps/Picture.tsx';
import { useNames } from '../apps/useApps.ts';
import { useHere, useStore } from '../context.ts';
import { Button, Popover, names } from '../controls.tsx';
import type { LayerRow } from '../types.ts';

export function Layers() {
  const { store } = useHere();
  const { page, layer, status, board } = useStore();
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const layers = page?.layers ?? [];
  const own = layers.filter(({ matches }) => !matches);
  const apps = layers.filter(({ matches }) => matches);
  /** the app layer that's on right now */
  const live = status?.boards.find(({ id }) => id === board?.id)?.appLayer;

  // one that was picked some other way, such as from the menu bar, may be out of sight
  useEffect(() => {
    list.current?.querySelector('.layer.on')?.scrollIntoView({ block: 'nearest' });
  }, [layer]);

  const row = (one: LayerRow) => (
    <Row key={one.name} layer={one} isOn={one.name === page?.layer} isLive={one.name === live} onShow={() => store.show(one.name)} />
  );
  return (
    <nav className="layers" aria-label="Layers">
      <div
        className="list" ref={list}
        onKeyDown={(event) => {
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (!step) return;
          event.preventDefault();
          const all = [...own, ...apps];
          const next = all[all.findIndex(({ name }) => name === page?.layer) + step];
          if (!next) return;
          store.show(next.name);
          list.current?.querySelector<HTMLElement>(`[data-layer="${CSS.escape(next.name)}"]`)?.focus();
        }}
      >
        {own.length > 0 && <h2>Layers</h2>}
        {own.map(row)}
        {page && <h2>Apps</h2>}
        {apps.map(row)}
        {page && apps.length === 0 && <p className="none">None yet. An app’s layer is on while the app is in front.</p>}
      </div>
      <div className="add">
        <Button disabled={!page} isOn={!!anchor} onClick={(event) => setAnchor(event.currentTarget.getBoundingClientRect())}>
          Add an app
        </Button>
      </div>
      {anchor && (
        <Popover anchor={anchor} title="Add an app" onClose={() => setAnchor(null)}>
          <header><h1>Add an app<small>Its layer is on while it’s in front</small></h1></header>
          <div className="body">
            <AppPicker
              onCancel={() => setAnchor(null)}
              onPick={({ match, name }) => {
                setAnchor(null);
                const there = apps.find(({ matches }) => matches!.some((one) => JSON.stringify(one) === JSON.stringify(match)));
                if (there) store.show(there.name);
                else store.add(name, [match]);
              }}
            />
          </div>
        </Popover>
      )}
    </nav>
  );
}

/** When a layer is on. Only this computer knows what its apps are called. */
export function useWhen({ matches, words }: LayerRow): string {
  const names = useNames(matches ?? []);
  return names.length > 0 ? names.join(', ') : words;
}

function Row({ layer, isOn, isLive, onShow }: { layer: LayerRow; isOn: boolean; isLive: boolean; onShow(): void }) {
  const { name, title, colour, matches, isEdited, hasProblem } = layer;
  const words = useWhen(layer);
  return (
    <button
      type="button" className={names({ layer: true, on: isOn })} data-layer={name} aria-current={isOn} tabIndex={isOn ? 0 : -1}
      title={words} onClick={onShow}
    >
      {matches ? (
        <Picture match={matches[0] ?? {}} />
      ) : (
        <span className={names({ picture: true, colour: true })} style={{ '--led': colour ?? undefined } as React.CSSProperties} />
      )}
      <span className={names({ title: true, edited: isEdited })}>{title}</span>
      <span className="signs">
        {hasProblem && <b className="sign bad" title="Something on it doesn’t work">!</b>}
        {isLive && <b className="sign live" title="It’s on right now">on</b>}
      </span>
      <span className="when">{words}</span>
    </button>
  );
}
