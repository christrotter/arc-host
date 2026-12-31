// A tool to try out what colours to print the keyboard in.

import { useEffect, useRef, useState, useSyncExternalStore } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { looks, titleOf } from './data.ts';
import { type Coat, FILAMENTS, FINISHES, type Finish, GROUPS, METALS, SCHEMES, coatFor, coatOf, filamentOf, groupOf, paints } from './paint.ts';
import { Picture } from './Picture.tsx';

type Reach = 'both' | 'half' | 'one';
const LOOKS = looks();
const isPart = (piece: string) => /^[LR]_(R\d|THUMB|PADDLE|TOP|RING|ball)/.test(piece);

export function Colours() {
  const { paint, schemes, colours } = useSyncExternalStore(paints.subscribe, paints.get);
  const [piece, setPiece] = useState<string>('R_body_shell');
  const [reach, setReach] = useState<Reach>('both');
  const [isLit, setLit] = useState(true);
  const [hasPalm, setPalm] = useState(true);
  const [name, setName] = useState('');
  const [isCopied, setCopied] = useState(false);
  const group = groupOf(piece)!;
  const now = coatOf(paint, piece)!;
  const isAlso = (one: string) => (reach === 'one' ? one === piece : groupOf(one)?.id === group.id && (reach === 'both' || one[0] === piece[0]));

  /** The narrower ones that it covers go, or they'd stay as they were. */
  const set = (some: Partial<Coat>) => {
    const kept = Object.entries(paint).filter(([key]) => {
      if (reach === 'one') return key !== piece;
      const isIts = key === group.id || key === `${key[0]}_${group.id}` || groupOf(key)?.id === group.id;
      return !isIts || (reach === 'half' && (key === group.id || key[0] !== piece[0]));
    });
    const key = reach === 'one' ? piece : reach === 'half' ? `${piece[0]}_${group.id}` : group.id;
    paints.set({ paint: { ...Object.fromEntries(kept), [key]: { ...now, ...some } } });
  };
  // the picker says so once, when it's closed. React only passes on what's picked on the way there
  const any = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const own = any.current!;
    const done = () => {
      const { colours: had } = paints.get();
      if (filamentOf(own.value) === own.value && !had.includes(own.value)) paints.set({ colours: [...had, own.value] });
    };
    own.addEventListener('change', done);
    return () => own.removeEventListener('change', done);
  }, []);
  const swatch = (title: string, hex: string, finish?: Finish) => {
    const isOn = hex === now.colour;
    return (
      <button
        key={hex} type="button" title={title} aria-label={title} aria-pressed={isOn} style={{ '--led': hex } as React.CSSProperties}
        className={names({ swatch: true, on: isOn, metal: !!finish })} onClick={() => set({ colour: hex, ...(finish ? { finish } : ['Metallic', 'Antique'].includes(now.finish) && METALS.some(([, one]) => one === now.colour) && { finish: 'Matte' as Finish }) })}
      />
    );
  };
  const all = { ...SCHEMES, ...schemes };
  const list = () =>
    GROUPS.map((one) => {
      const { id, title, like } = one;
      const say = ({ colour, finish }: Coat) => `${filamentOf(colour)}${filamentOf(colour) === colour ? '' : ` (${colour})`}, ${finish.toLowerCase()}`;
      const [left, right] = (['L', 'R'] as const).map((side) => say(coatFor(paint, side, one)));
      const ones = Object.entries(paint).filter(([key]) => like.test(key.slice(2)) && key !== `${key[0]}_${id}`).map(([key, coat]) => `\n  ${isPart(key) ? titleOf(key) : key}: ${say(coat)}`);
      return `${title}: ${left === right ? left : `left ${left}; right ${right}`}${ones.join('')}`;
    }).join('\n');

  return (
    <div className="frame print">
      <div className="bar"><b>Print colours</b><span className="note">Click a part of the keyboard. Drag to turn it, scroll to come closer.</span><span className="grow" />
        <label className="check"><input type="checkbox" checked={isLit} onChange={() => setLit(!isLit)} /> Lights</label>
        <label className="check"><input type="checkbox" checked={hasPalm} onChange={() => setPalm(!hasPalm)} /> Palm rests</label>
      </div>
      <aside>
        <h2>Parts</h2>
        {GROUPS.map(({ id, title, like }) => {
          const first = Object.keys(LOOKS).find((key) => like.test(key.slice(2)));
          const stands = { shell: 'body_shell', base: 'body_bottom', back: 'body_back', well: 'body_keywell', palm: 'body_palm', palmbase: 'body_rest', plate: 'body_fascia', dpad: 'dpad_pad' }[id];
          const [left, right] = (['L', 'R'] as const).map((side) => coatOf(paint, `${side}_${stands ?? first!.slice(2)}`)!.colour);
          return (
            <button key={id} type="button" className={names({ layer: true, on: id === group.id })} onClick={() => (setPiece(`R_${stands ?? first!.slice(2)}`), reach === 'one' && setReach('both'))}>
              <i style={{ background: `linear-gradient(90deg, ${left} 50%, ${right} 50%)` }} /><span>{title}</span>
            </button>
          );
        })}
      </aside>
      <main>
        <header className="painter">
          <div>
            <h1>{reach === 'one' && isPart(piece) ? titleOf(piece) : group.title}</h1>
            <Segments
              label="What to colour" on={reach} onPick={setReach}
              options={[{ value: 'both' as Reach, title: 'Both halves' }, { value: 'half' as Reach, title: piece.startsWith('L') ? 'Left half' : 'Right half' }, { value: 'one' as Reach, title: 'Only this piece' }]}
            />
          </div>
          <div>
            <span>{filamentOf(now.colour)}</span>
            <div className="swatches" role="group" aria-label="Colour">
              {FILAMENTS.map(([title, hex]) => swatch(title, hex))}
            </div>
            <div className="more">
              <span>Metallic</span><span>Your colours</span>
              <div className="swatches" role="group" aria-label="Metallic">{METALS.map(([title, hex, finish]) => swatch(title, hex, finish))}</div>
              <div className="swatches" role="group" aria-label="Your colours">
                {colours.map((hex) => swatch(hex, hex))}
                <label className="swatch any" title="Add a colour" style={{ '--led': now.colour } as React.CSSProperties}>+<input ref={any} type="color" aria-label="Add a colour" value={now.colour} onChange={({ target }) => set({ colour: target.value })} /></label>
                {colours.includes(now.colour) && <Button isSmall title="Takes it off this list. Parts keep it" onClick={() => paints.set({ colours: colours.filter((one) => one !== now.colour) })}>Remove {now.colour}</Button>}
              </div>
            </div>
          </div>
          <div>
            <span>Finish</span>
            <Segments label="Finish" options={(Object.keys(FINISHES) as Finish[]).map((one) => ({ value: one, title: one }))} on={now.finish} onPick={(finish) => set({ finish })} />
          </div>
          <div className="schemes">
            <span>Schemes</span>
            <div>
              {Object.entries(all).map(([title, one]) => (
                <span key={title} className="scheme">
                  <Button isSmall isOn={JSON.stringify(one) === JSON.stringify(paint)} onClick={() => paints.set({ paint: one })}>{title}</Button>
                  {title in schemes && <Button isSmall look="plain" title={`Delete ${title}`} aria-label={`Delete ${title}`} onClick={() => paints.set({ schemes: Object.fromEntries(Object.entries(schemes).filter(([it]) => it !== title)) })}>✕</Button>}
                </span>
              ))}
              <form onSubmit={(event) => (event.preventDefault(), name.trim() && !(name.trim() in SCHEMES) && (paints.set({ schemes: { ...schemes, [name.trim()]: paint } }), setName('')))}>
                <input className="field-text" placeholder="Name to save it" aria-label="Name to save it" value={name} onChange={({ target }) => setName(target.value)} />
                <Button isSmall type="submit" disabled={!name.trim() || name.trim() in SCHEMES}>Save</Button>
              </form>
              <Button isSmall onClick={() => void navigator.clipboard.writeText(list()).then(() => (setCopied(true), setTimeout(() => setCopied(false), 1500)))}>{isCopied ? 'Copied' : 'Copy the list'}</Button>
            </div>
          </div>
        </header>
        <Picture label="The keyboard" part={null} looks={LOOKS} background={null} isLoose isPieces isDark={!isLit} hasPalm={hasPalm} onPick={(one) => groupOf(one) && setPiece(one)} onHover={() => {}} marked={ALL.filter(isAlso)} />
      </main>
    </div>
  );
}

const ALL = ['L', 'R'].flatMap((side) => [
  ...['shell', 'back', 'tray', 'bottom', 'insert', 'keywell', 'palm', 'rest', 'fascia', 'thumb', 'top2', 'hat', 'dshell', 'arm', 'capper', 'caps', 'finhold', 'ffc'].map((one) => `${side}_body_${one}`),
  ...['base', 'cap', 'pad'].map((one) => `${side}_dpad_${one}`),
  ...Object.keys(LOOKS).filter((key) => key[0] === side && isPart(key)),
]);
