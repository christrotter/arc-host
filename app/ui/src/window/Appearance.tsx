// How the window looks: the theme, light or dark, and the palette.

import type { CSSProperties } from 'react';

import { useHere, useStore } from '../context.ts';
import { Segments, names } from '../controls.tsx';
import { type Palette, type Theme, namesFor } from '../theme/format.ts';
import { modeOf, pickedOf } from '../theme/wear.ts';
import type { AppSettings } from '../types.ts';
import { Block } from './Page.tsx';
import { Palettes } from './Palettes.tsx';
import { useKeyboardColours } from './useTheme.ts';

const MODES: { value: NonNullable<AppSettings['appearance']>; title: string }[] = [
  { value: 'auto', title: 'Auto' },
  { value: 'light', title: 'Light' },
  { value: 'dark', title: 'Dark' },
];

export function Appearance() {
  const { store } = useHere();
  const { status, themes: all } = useStore();
  const settings = status?.settings.app;
  if (!all) return null;
  const on = pickedOf(all, settings);
  const { appearance = 'auto' } = settings ?? {};
  return (
    <>
      <Block title="Theme">
        <div className="themes" role="radiogroup" aria-label="Theme">
          {all.themes.map((theme) => (
            <button
              key={theme.id} type="button" role="radio" aria-checked={theme === on.theme} className={names({ theme: true, on: theme === on.theme })}
              onClick={() => store.set({ theme: theme.id })}
            >
              <Small theme={theme} palette={pickedOf(all, { ...settings, theme: theme.id }).palette} mode={modeOf(appearance)} />
              <span>{theme.name}</span>
            </button>
          ))}
        </div>
        {all.problems.map(({ id, words, isFatal }, i) => <p key={i} className={isFatal ? 'bad' : 'note'} data-theme-problem>{id}: {words}</p>)}
      </Block>
      <Block title="Mode">
        <Segments label="Mode" options={MODES} on={appearance} onPick={(value) => store.set({ appearance: value })} />
      </Block>
      <Palettes all={all} {...on} />
    </>
  );
}

/** A small window in a theme's own colours, font and corners. */
function Small({ theme, palette, mode }: { theme: Theme; palette: Palette; mode: 'light' | 'dark' }) {
  const all = namesFor(theme, palette, mode, useKeyboardColours());
  const style = Object.fromEntries(Object.entries(all).map(([name, value]) => [`--${name}`, value])) as CSSProperties;
  return <span className="small-window" style={style} aria-hidden><i><b>Aa</b></i><span><em /><em /><u /></span></span>;
}
