import { useEffect, useRef, useState } from 'react';

import { type Font, fontOf } from '../board/measure.ts';
import { useHere, useStore } from '../context.ts';
import type { Mode, Theme } from '../theme/format.ts';
import { loadFonts, modeOf, onSystemMode, themesWith, wear } from '../theme/wear.ts';

/** The theme that's on the page, and its font for the legends. */
export interface Worn {
  theme: Theme;
  mode: Mode;
  font: Font;
}

/** How often the user's own themes are looked at, while one of them can be seen or picked. */
const LOOK = 1000;

/** Follows the user's own themes, so one that's being made is seen at once. */
function useOwnThemes() {
  const { shell, store } = useHere();
  const { status, tab, themes } = useStore();
  const worn = status?.settings.app.theme;
  const isFollowed = tab === 'settings' || !!themes?.themes.find(({ id }) => id === worn)?.isOwn;
  const seen = useRef('');
  useEffect(() => {
    let isOver = false;
    let timer = 0;
    const look = async () => {
      if (!document.hidden || !store.get().themes) {
        const own = await shell.themes(seen.current).catch(() => null);
        if (isOver) return;
        if (own) seen.current = own.stamp;
        if (own || !store.get().themes) store.setThemes(themesWith(own?.themes ?? [], store.get().themes?.themes));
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

/** Puts the theme that the user picked on the page. Null until its font is there. */
export function useTheme(): Worn | null {
  useOwnThemes();
  const { status, board, service, themes } = useStore();
  const { theme: wanted, appearance } = status?.settings.app ?? {};
  const colours = status?.boards.find(({ id }) => id === board?.id)?.palette?.colours.join();
  const [worn, setWorn] = useState<Worn | null>(null);
  const [mode, setMode] = useState(modeOf(appearance));

  useEffect(() => {
    const change = () => setMode(modeOf(appearance));
    change();
    return onSystemMode(change);
  }, [appearance]);

  const isKnown = status !== null || service === 'gone';
  const theme = themes && (themes.themes.find(({ id }) => id === wanted) ?? themes.themes[0]!);
  useEffect(() => {
    // before the service has said which one it is, any would only flash by
    if (!isKnown || !theme) return;
    let isOver = false;
    void loadFonts(theme).then(() => {
      if (isOver) return;
      wear(theme, mode, colours?.split(',').filter(Boolean));
      const style = getComputedStyle(document.documentElement);
      setWorn({ theme, mode, font: fontOf(style.getPropertyValue('--weight'), style.getPropertyValue('--legend-font')) });
    });
    return () => {
      isOver = true;
    };
  }, [isKnown, theme, mode, colours]);
  return worn;
}
