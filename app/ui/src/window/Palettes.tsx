// The palettes on the Settings page: which one goes with the theme, and the user's own. One that's being made is on the page
// at once, and in its file when it's saved.

import { useEffect, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Text } from '../controls.tsx';
import { type Palette, type Theme, paletteOf, textOf } from '../theme/format.ts';
import { PARTS, coloursIn, isColour, plain, withColour } from '../theme/palette.ts';
import { type Themes, themesWith } from '../theme/wear.ts';
import { useKeyboardColours } from './useTheme.ts';

const YOURS = 'yours:';
const isYours = ({ key }: Palette) => key.startsWith(YOURS);

interface Props {
  all: Themes;
  theme: Theme;
  /** the one that's picked */
  palette: Palette;
}

export function Palettes({ all, theme, palette }: Props) {
  const { store } = useHere();
  const { status, draft } = useStore();
  const keyboard = useKeyboardColours();
  const pick = (key: string) => {
    store.setDraft(null);
    store.set({ theme: theme.id, palettes: { ...status?.settings.app.palettes, [theme.id]: key } });
  };
  const own = theme.palettes.flatMap((key) => all.palettes.find((one) => one.key === key) ?? []);
  const nameOf = ({ key, name }: Palette) => {
    const from = own.some((one) => one.key === key) ? null : all.themes.find(({ palettes }) => palettes.includes(key));
    return from ? `${name} (${from.name})` : name;
  };
  const others = all.palettes.filter((one) => !own.includes(one));
  const groups = [
    { title: 'With this theme', palettes: own },
    { title: 'Yours', palettes: others.filter(isYours) },
    { title: 'For any theme', palettes: others.filter(({ key }) => key.startsWith('app:')) },
    { title: 'From other themes', palettes: others.filter(({ key }) => key.startsWith('theme:')) },
  ];
  return (
    <>
      <li className="top-down">
        <span className="what">Palette</span>
        <div className="palettes" role="radiogroup" aria-label="Palette">
          {groups.filter(({ palettes }) => palettes.length > 0).map(({ title, palettes }) => (
            <div key={title}>
              <p className="note">{title}</p>
              <div className="chips">
                {palettes.map((one) => {
                  const colours = plain(one.colours, keyboard);
                  return (
                    <Button key={one.key} role="radio" aria-checked={one === palette} isOn={one === palette} onClick={() => pick(one.key)}>
                      <span className="colours">{PARTS.map(({ part }) => colours[part] && <i key={part} style={{ background: colours[part] }} />)}</span>
                      {nameOf(one)}
                    </Button>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
      </li>
      {draft
        ? <Making draft={draft} palette={palette} keyboard={keyboard} all={all} onPick={pick} />
        : (
          <li>
            <span className="what" />
            <Button isSmall onClick={() => store.setDraft({ ...palette, name: isYours(palette) ? palette.name : `My ${palette.name}` })}>Customize…</Button>
            <span className="note">Makes one of your own from it</span>
          </li>
        )}
    </>
  );
}

/** A file's name for a palette's, that none has yet. */
function idFor(name: string, palettes: Palette[]): string {
  const id = name.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '') || 'palette';
  for (let i = 1; ; i++) {
    const next = i === 1 ? id : `${id}-${i}`;
    if (!palettes.some(({ key }) => key === YOURS + next)) return next;
  }
}

/** Another name if one of the user's has it. */
function nameFor(name: string, palettes: Palette[]): string {
  const isThere = (one: string) => palettes.some((other) => isYours(other) && other.name === one);
  for (let i = 1; ; i++) {
    const next = i === 1 ? name : `${name} ${i}`;
    if (!isThere(next)) return next;
  }
}

/** A palette in text: a file's, or colours from anywhere. */
function broughtIn(text: string, draft: Palette): Palette | null {
  try {
    const its = paletteOf(draft.key, { name: draft.name, ...JSON.parse(text) }, { isColour: (value) => CSS.supports('color', value) }, () => {});
    if (its) return its;
  } catch {
    // it isn't a file
  }
  const colours = coloursIn(text);
  return colours && { ...draft, colours, light: {}, dark: {} };
}

interface MakingProps extends Omit<Props, 'theme'> {
  draft: Palette;
  keyboard: string[];
  onPick(key: string): void;
}

function Making({ draft, palette, keyboard, all, onPick }: MakingProps) {
  const { store, shell } = useHere();
  const [pasted, setPasted] = useState('');
  const [isSure, setSure] = useState(false);
  const [isBusy, setBusy] = useState(false);
  // what's picked may be deleted from its folder meanwhile
  const canSave = isYours(draft) && draft.key === palette.key;
  useEffect(() => setSure(false), [draft.key]);
  const colours = plain(draft.colours, keyboard);
  const name = draft.name.trim();

  /** Does something with the user's palettes, and has what's in their folder on the page before anything's picked. */
  const andLook = async (work: () => Promise<void>, key: string) => {
    setBusy(true);
    try {
      await work();
      const own = await shell.themes('');
      store.setThemes(themesWith(own, store.get().themes));
      onPick(key);
    } catch (why) {
      store.tell(String(why));
    }
    setBusy(false);
  };
  const save = (id: string, its: Palette) => void andLook(() => shell.savePalette(id, textOf(its)), YOURS + id);
  const saveNew = () => {
    const its = { ...draft, name: nameFor(name, all.palettes) };
    save(idFor(its.name, all.palettes), its);
  };
  const id = draft.key.slice(YOURS.length);
  return (
    <>
      {PARTS.map(({ part, title, words, isNeeded }) => {
        const colour = colours[part];
        const set = (value: string | null) => store.setDraft(withColour(draft, part, value));
        return (
          <li key={part} className="palette-colour">
            <span className="what">{title}</span>
            {colour
              ? (
                <>
                  <input type="color" aria-label={title} value={colour} onChange={({ target }) => set(target.value)} />
                  <Text
                    aria-label={`${title}, as a number`} value={colour}
                    onType={(text) => {
                      const typed = text.trim().replace(/^#?/, '#').toLowerCase();
                      if (isColour(typed)) set(typed);
                    }}
                  />
                </>
              )
              : <Button isSmall onClick={() => set(part === 'paper' ? '#f6f1e7' : colours.main)}>Add</Button>}
            {colour && !isNeeded && <Button isSmall onClick={() => set(null)}>Leave out</Button>}
            <span className="note">{words}</span>
          </li>
        );
      })}
      <li className="palette-words">
        <span className="what">Bring colours in</span>
        <Text
          aria-label="Bring colours in" placeholder="Paste a palette, or a link with its colours" value={pasted}
          onType={(text) => {
            setPasted(text);
            const its = broughtIn(text, draft);
            if (its) store.setDraft({ ...its, key: draft.key });
          }}
        />
        {pasted.trim() && !broughtIn(pasted, draft) && <p className="note">It needs at least three colours, such as #1f3d36</p>}
      </li>
      <li className="palette-words">
        <span className="what">Its name</span>
        <Text aria-label="Its name" value={draft.name} onType={(typed) => store.setDraft({ ...draft, name: typed })} />
      </li>
      <li>
        <span className="what" />
        {canSave && <Button isSmall look="main-one" disabled={!name || isBusy} onClick={() => save(id, { ...draft, name })}>Save</Button>}
        <Button isSmall look={canSave ? undefined : 'main-one'} disabled={!name || isBusy} onClick={saveNew}>Save as new</Button>
        <Button isSmall onClick={() => store.setDraft(null)}>Cancel</Button>
        {canSave && !isSure && <Button isSmall onClick={() => setSure(true)}>Delete…</Button>}
        {canSave && isSure && (
          <Button isSmall look="danger" disabled={isBusy} onClick={() => void andLook(() => shell.deletePalette(id), '')}>
            Delete “{palette.name}”
          </Button>
        )}
      </li>
    </>
  );
}
