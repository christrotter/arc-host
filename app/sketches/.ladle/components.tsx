// Each sketch wears one of the app's own themes, picked in the bar over it.

import type { GlobalProvider } from '@ladle/react';
import { useEffect, useState } from 'react';

import '../../ui/src/app.css';
import { type Themes, loadFonts, pickedOf, themesWith, wear } from '../../ui/src/theme/wear.ts';
import '../src/sketch.css';

const KEY = 'arc-sketch-look';
const all: Themes = themesWith(null);

export const Provider: GlobalProvider = ({ children }) => {
  const [look, setLook] = useState<{ theme: string; mode: 'light' | 'dark' }>(() => JSON.parse(localStorage.getItem(KEY) ?? 'null') ?? { theme: 'system', mode: 'light' });
  const [isWorn, setWorn] = useState(false);
  useEffect(() => {
    localStorage.setItem(KEY, JSON.stringify(look));
    const { theme, palette } = pickedOf(all, { theme: look.theme });
    void loadFonts(theme).then(() => {
      wear(theme, palette, look.mode);
      setWorn(true);
    });
  }, [look]);
  return (
    <div className="sketch">
      <div className="looks">
        <select aria-label="Theme" value={look.theme} onChange={({ target }) => setLook({ ...look, theme: target.value })}>
          {all.themes.map(({ id, name }) => <option key={id} value={id}>{name}</option>)}
        </select>
        <button type="button" onClick={() => setLook({ ...look, mode: look.mode === 'light' ? 'dark' : 'light' })}>{look.mode === 'light' ? 'Light' : 'Dark'}</button>
        <span>A sketch: nothing here reaches a keyboard</span>
      </div>
      {isWorn && children}
    </div>
  );
};
