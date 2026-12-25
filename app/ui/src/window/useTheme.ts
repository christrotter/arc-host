import { useEffect, useState } from 'react';

import { type Font, fontOf } from '../board/measure.ts';
import { useStore } from '../context.ts';
import { type Mode, THEMES, type Theme, loadFonts, modeOf, onSystemMode, wear } from '../theme.ts';

/** The theme that's on the page, and its font for the legends. */
export interface Worn {
  theme: Theme;
  mode: Mode;
  font: Font;
}

/** Puts the theme that the user picked on the page. Null until its font is there. */
export function useTheme(): Worn | null {
  const { status, board, service } = useStore();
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
  useEffect(() => {
    // before the service has said which one it is, any would only flash by
    if (!isKnown) return;
    let isOver = false;
    const theme = THEMES.find(({ id }) => id === wanted) ?? THEMES[0]!;
    void loadFonts(theme).then(() => {
      if (isOver) return;
      wear(theme, mode, colours?.split(',').filter(Boolean));
      const style = getComputedStyle(document.documentElement);
      setWorn({ theme, mode, font: fontOf(style.getPropertyValue('--weight'), style.getPropertyValue('--font')) });
    });
    return () => {
      isOver = true;
    };
  }, [isKnown, wanted, mode, colours]);
  return worn;
}
