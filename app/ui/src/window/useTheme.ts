import { useEffect, useRef, useState } from 'react';

import { type Font, fontOf } from '../board/measure.ts';
import { useHere, useStore } from '../context.ts';
import type { Mode, Palette, Theme } from '../theme/format.ts';
import { FIRST_COLOURS, loadFonts, modeOf, onSystemMode, pickedOf, themesWith, wear } from '../theme/wear.ts';

/** The theme that's on the page, and its font for the legends. */
export interface Worn {
  theme: Theme;
  palette: Palette;
  mode: Mode;
  font: Font;
}

/** How often the user's own themes are looked at, while one of them can be seen or picked. */
const LOOK = 1000;

/** Follows the user's own themes, so one that's being made is seen at once. */
function useOwnThemes() {
  const { shell, store } = useHere();
  const { status, tab, themes } = useStore();
  const on = themes && pickedOf(themes, status?.settings.app);
  const isFollowed = tab === 'settings' || !!on && (on.theme.isOwn || on.palette.key.startsWith('yours:'));
  const seen = useRef('');
  useEffect(() => {
    let isOver = false;
    let timer = 0;
    const look = async () => {
      if (!document.hidden || !store.get().themes) {
        const own = await shell.themes(seen.current).catch(() => null);
        if (isOver) return;
        if (own) seen.current = own.stamp;
        if (own || !store.get().themes) store.setThemes(themesWith(own, store.get().themes));
      }
      if (isFollowed) timer = window.setTimeout(look, LOOK);
    };
    void look();
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  }, [shell, store, isFollowed]);
}

/** The keyboard's own colours, or some to go on with until it has said them. */
export function useKeyboardColours(): string[] {
  const { status, board } = useStore();
  const colours = status?.boards.find(({ id }) => id === board?.id)?.palette?.colours;
  return colours?.length ? colours : FIRST_COLOURS;
}

/** Puts the theme that the user picked on the page. Null until its font is there. */
export function useTheme(): Worn | null {
  useOwnThemes();
  const { status, service, themes, draft } = useStore();
  const { appearance } = status?.settings.app ?? {};
  const colours = useKeyboardColours().join();
  const [worn, setWorn] = useState<Worn | null>(null);
  const [mode, setMode] = useState(modeOf(appearance));

  useEffect(() => {
    const change = () => setMode(modeOf(appearance));
    change();
    return onSystemMode(change);
  }, [appearance]);

  const isKnown = status !== null || service === 'gone';
  const picked = themes && pickedOf(themes, status?.settings.app);
  const theme = picked?.theme;
  const palette = draft ?? picked?.palette;
  useEffect(() => {
    // before the service has said which one it is, any would only flash by
    if (!isKnown || !theme || !palette) return;
    let isOver = false;
    void loadFonts(theme).then(() => {
      if (isOver) return;
      wear(theme, palette, mode, colours.split(','));
      const style = getComputedStyle(document.documentElement);
      setWorn({ theme, palette, mode, font: fontOf(style.getPropertyValue('--weight'), style.getPropertyValue('--legend-font')) });
    });
    return () => {
      isOver = true;
    };
  }, [isKnown, theme, palette, mode, colours]);
  return worn;
}
