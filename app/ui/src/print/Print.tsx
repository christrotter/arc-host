// Print colours: a click on a piece of the keyboard, and then its colour. It fills the page, as an editor does. Nothing here
// goes to the keyboard.

import { type CSSProperties, useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Check, Segments, Text, names } from '../controls.tsx';
import { type Coat, FINISHES, FIRST, type Finish, GROUPS, type Paint, type Reach, coatFor, coatOf, groupOf, isIn, isSame, painted, painting } from '../model/coats.ts';
import { Pieces, inLook } from '../model/Model.tsx';
import type { Look } from '../types.ts';
import { FILAMENTS, METALS, type Print as Kept, SCHEMES, filamentOf, isPart, listOf, printOf, using } from './paint.ts';

/** A piece of the case for each group that has any, which stands for it. */
const STANDS: Record<string, string> = {
  shell: 'body_shell', base: 'body_bottom', well: 'body_keywell', palm: 'body_palm', palmbase: 'body_rest', plate: 'body_fascia', back: 'body_back',
  fingers: 'R2_C3', thumbs: 'THUMB_2', paddles: 'PADDLE_2', dpad: 'dpad_pad', ball: 'ball', wheels: 'TOP_UPPER', ring: 'RING',
};
const BODY = [
  ...['shell', 'back', 'tray', 'bottom', 'insert', 'keywell', 'palm', 'rest', 'fascia', 'thumb', 'top2', 'hat', 'dshell', 'arm', 'capper', 'caps', 'finhold', 'ffc'].map((one) => `body_${one}`),
  ...['base', 'cap', 'pad'].map((one) => `dpad_${one}`),
];
const FINISH_NAMES = (Object.keys(FINISHES) as Finish[]).map((value) => ({ value, title: value }));
/** Changes of one kind that come closer together than this are one to undo, as from the colour picker. In ms. */
const STROKE = 600;
/** Kept once nothing has changed for this long, in ms. */
const SETTLED = 400;
/** The scheme that the keyboard is shown in, if it isn't the first. */
const MINE = 'My keyboard';

/** What's kept of this, and written down once it has settled. */
function useKept() {
  const { store } = useHere();
  const [kept, setKept] = useState<Kept>(() => printOf(store.settings().print));
  const now = useRef(kept);
  const timer = useRef(0);
  const write = useCallback(() => {
    if (!timer.current) return;
    clearTimeout(timer.current);
    timer.current = 0;
    void store.set({ print: now.current });
  }, [store]);
  const keep = useCallback((some: Partial<Kept>) => {
    now.current = { ...now.current, ...some };
    setKept(now.current);
    clearTimeout(timer.current);
    timer.current = window.setTimeout(write, SETTLED);
  }, [write]);
  useEffect(() => write, [write]);
  return [kept, keep, now] as const;
}

/** The paints before this one and after it. */
function useSteps(now: { current: Kept }, keep: (some: Partial<Kept>) => void) {
  const [{ past, next }, setSteps] = useState<{ past: Paint[]; next: Paint[] }>({ past: [], next: [] });
  const last = useRef({ kind: '', at: 0 });
  const paint = (to: Paint, kind: string) => {
    const from = now.current.paint;
    if (isSame(from, to)) return;
    const isMore = last.current.kind === kind && Date.now() - last.current.at < STROKE;
    last.current = { kind, at: Date.now() };
    setSteps({ past: isMore ? past : [...past, from], next: [] });
    keep({ paint: to });
  };
  const undo = () => {
    if (!past.length) return;
    last.current.kind = '';
    setSteps({ past: past.slice(0, -1), next: [now.current.paint, ...next] });
    keep({ paint: past.at(-1)! });
  };
  const redo = () => {
    if (!next.length) return;
    last.current.kind = '';
    setSteps({ past: [...past, now.current.paint], next: next.slice(1) });
    keep({ paint: next[0]! });
  };
  return { paint, undo, redo, canUndo: past.length > 0, canRedo: next.length > 0 };
}

interface Props {
  page: Look;
  /** the keyboard that's on show */
  board: string | null;
  onClose(): void;
}

export function Print({ page, board, onClose }: Props) {
  const { store } = useHere();
  const [kept, keep, now] = useKept();
  const { paint, schemes, colours, used } = kept;
  const steps = useSteps(now, keep);
  const [piece, setPiece] = useState('R_body_shell');
  const [reach, setReach] = useState<Reach>('both');
  const [isLit, setLit] = useState(true);
  const [hasPalm, setPalm] = useState(true);
  const [name, setName] = useState('');
  const [isCopied, setCopied] = useState(false);
  const sheet = useRef<HTMLDivElement>(null);
  const group = groupOf(piece)!;
  const coat = coatOf(paint, piece)!;
  const mine = (board !== null && used[board]) || FIRST;

  useEffect(() => painted.try(paint), [paint]);
  useEffect(() => () => painted.try(null), []);
  useEffect(() => sheet.current?.focus(), []);
  const keys = useRef<(event: KeyboardEvent) => void>(() => {});
  keys.current = (event) => {
    if (event.key === 'Escape' && !event.defaultPrevented && !document.querySelector('.popover')) return onClose();
    const isTyping = event.target instanceof HTMLInputElement && event.target.type === 'text' && event.target.value;
    if (!event.metaKey || event.ctrlKey || event.altKey || isTyping) return;
    if (event.key === 'z') event.shiftKey ? steps.redo() : steps.undo();
    else if (event.key === 'y' && !event.shiftKey) steps.redo();
    else return;
    // or the window would undo a change to a layer, which can't be seen from here
    event.preventDefault();
  };
  useEffect(() => {
    const pressed = (event: KeyboardEvent) => keys.current(event);
    window.addEventListener('keydown', pressed, true);
    return () => window.removeEventListener('keydown', pressed, true);
  }, []);

  const titleOf = (one: string) => {
    if (one.endsWith('_ball')) return page.balls[one.startsWith('L') ? 0 : 1].title;
    return page.parts[inLook(one)]?.title ?? `${one.startsWith('L') ? 'Left' : 'Right'} half, ${groupOf(one)?.title.toLowerCase() ?? one} (${one.slice(2).replace(/^(body|dpad)_/, '')})`;
  };
  const all = useMemo(() => ['L', 'R'].flatMap((side) => [
    ...[...BODY, 'ball'].map((one) => `${side}_${one}`), ...Object.keys(page.parts).filter((one) => one.startsWith(side) && isPart(one)),
  ]), [page.parts]);
  const marked = useMemo(() => all.filter((one) => isIn(piece, reach, one)), [all, piece, reach]);

  const set = (some: Partial<Coat>, kind = '') => steps.paint(painting(now.current.paint, piece, reach, some), kind && `${kind} ${piece} ${reach}`);
  const isMetal = METALS.some(([, hex]) => hex === coat.colour);
  const swatch = (title: string, hex: string, finish?: Finish) => (
    <button
      key={hex} type="button" title={title} aria-label={title} aria-pressed={hex === coat.colour} style={{ '--led': hex } as CSSProperties}
      className={names({ swatch: true, on: hex === coat.colour, metal: finish })}
      // a metal's finish goes with it, and not on to a plain colour
      onClick={() => set({ colour: hex, ...(finish ? { finish } : isMetal && { finish: 'Matte' as Finish }) })}
    />
  );
  // the picker says so once, when it's closed. React only passes on what's picked on the way there
  const any = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const own = any.current!;
    const done = () => {
      const { colours: had } = now.current;
      if (filamentOf(own.value) === own.value && !had.includes(own.value)) keep({ colours: [...had, own.value] });
    };
    own.addEventListener('change', done);
    return () => own.removeEventListener('change', done);
  }, [keep, now]);

  const isTaken = name.trim() in SCHEMES || name.trim() === MINE;
  const save = () => {
    if (!name.trim() || isTaken) return;
    keep({ schemes: { ...schemes, [name.trim()]: paint } });
    setName('');
  };
  const copy = () => navigator.clipboard.writeText(listOf(paint, titleOf)).then(
    () => (setCopied(true), setTimeout(() => setCopied(false), 1500)), (why) => store.tell(String(why)),
  );
  const scheme = (title: string, one: Paint) => <Button key={title} isSmall isOn={isSame(one, paint)} onClick={() => steps.paint(one, '')}>{title}</Button>;
  return (
    <div className="sheet print" role="dialog" aria-label="Print colours" tabIndex={-1} ref={sheet}>
      <header>
        <span className="grow begin">
          <Check title="Lights" isOn={isLit} onSet={setLit} />
          <Check title="Palm rests" isOn={hasPalm} onSet={setPalm} />
        </span>
        <h1>Print colours<small>Click a part. Drag to turn the keyboard, scroll to zoom.</small></h1>
        <span className="grow">
          <Button disabled={!steps.canUndo} title="⌘Z" onClick={steps.undo}>Undo</Button>
          <Button disabled={!steps.canRedo} title="⇧⌘Z or ⌘Y" onClick={steps.redo}>Redo</Button>
          <Button
            look="main-one" disabled={board === null || isSame(paint, mine)} title="Arc Host shows your keyboard in these colours"
            onClick={() => board !== null && keep({ used: using(used, board, paint) })}
          >
            Use for my keyboard
          </Button>
          <Button look="plain" aria-label="Close" title="Close (Esc)" onClick={onClose}>✕</Button>
        </span>
      </header>
      <nav aria-label="Parts">
        {GROUPS.map((one) => {
          const [left, right] = [coatFor(paint, 'L', one).colour, coatFor(paint, 'R', one).colour];
          return (
            <button
              key={one.id} type="button" className={names({ item: true, on: one === group })} aria-current={one === group}
              onClick={() => (setPiece(`R_${STANDS[one.id]}`), reach === 'one' && setReach('both'))}
            >
              <span className="picture colour" style={{ '--led': `linear-gradient(90deg, ${left} 50%, ${right} 50%)` } as CSSProperties} />
              <span className="title">{one.title}</span>
            </button>
          );
        })}
      </nav>
      <div className="painter">
        <section aria-label="Colour">
          <h2>{reach === 'one' ? titleOf(piece) : group.title}: {filamentOf(coat.colour)}</h2>
          <Segments<Reach>
            label="What to colour" on={reach} onPick={setReach}
            options={[{ value: 'both', title: 'Both halves' }, { value: 'half', title: piece.startsWith('L') ? 'Left half' : 'Right half' }, { value: 'one', title: 'Only this piece' }]}
          />
          <Segments label="Finish" options={FINISH_NAMES} on={coat.finish} onPick={(finish) => set({ finish })} />
        </section>
        <section className="plain" aria-label="Plain">
          <h3>Plain</h3>
          <div className="swatches">{FILAMENTS.map(([title, hex]) => swatch(title, hex))}</div>
        </section>
        <section aria-label="Metallic and your own">
          <h3>Metallic</h3>
          <div className="swatches">{METALS.map(([title, hex, finish]) => swatch(title, hex, finish))}</div>
          <h3>Your colours</h3>
          <div className="swatches">
            {colours.map((hex) => swatch(hex, hex))}
            <label className="swatch any" title="Add a colour" style={{ '--led': 'var(--button)' } as CSSProperties}>
              +<input ref={any} type="color" aria-label="Add a colour" value={coat.colour} onChange={({ target }) => set({ colour: target.value }, 'any')} />
            </label>
            {colours.includes(coat.colour) && (
              <Button isSmall title="Parts keep this colour" onClick={() => keep({ colours: colours.filter((one) => one !== coat.colour) })}>Remove {coat.colour}</Button>
            )}
          </div>
        </section>
        <section className="schemes" aria-label="Schemes">
          <h3>Schemes</h3>
          <div>
            {Object.entries(SCHEMES).map(([title, one]) => scheme(title, one))}
            {mine !== FIRST && scheme(MINE, mine)}
            {Object.entries(schemes).map(([title, one]) => (
              <span key={title} className="own">
                {scheme(title, one)}
                <Button
                  isSmall look="plain" title={`Delete ${title}`} aria-label={`Delete ${title}`}
                  onClick={() => keep({ schemes: Object.fromEntries(Object.entries(schemes).filter(([other]) => other !== title)) })}
                >
                  ✕
                </Button>
              </span>
            ))}
          </div>
          <div>
            <Text value={name} placeholder="Name" aria-label="Name" isWrong={isTaken} onType={setName} onKeyDown={(event) => event.key === 'Enter' && save()} />
            <Button isSmall disabled={!name.trim() || isTaken} onClick={save}>Save scheme</Button>
            <Button isSmall title="Each part with its colour, as text" onClick={copy}>{isCopied ? 'Copied' : 'Copy the list'}</Button>
          </div>
        </section>
      </div>
      <Pieces look={page} hasPalm={hasPalm} isLit={isLit} marked={marked} onPick={setPiece} />
    </div>
  );
}

/** The keyboard on show has the colours that were picked for it, on every page. */
export function useKeyboardPaint() {
  const { board, status } = useStore();
  const own = board?.id ? status?.settings.app.print?.used?.[board.id] : undefined;
  // the service says it all again with each change
  const now = useRef(own);
  if (!(own && now.current && isSame(own, now.current))) now.current = own;
  const paint = now.current;
  useEffect(() => painted.wear(paint ?? FIRST), [paint]);
}
