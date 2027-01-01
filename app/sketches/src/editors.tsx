// The editors as the user sketched them, one for each kind of part. The model is always at the bottom: nothing to set is under it.

import { type ReactNode, useEffect, useState } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { HAPTICS, LAYERS, type Layer, TRIGGERS, codeOf, finsOf, looks as made, titleOf } from './data.ts';
import type { Keep } from './history.ts';
import { Animation, Box, Codes, Colours, Haptic, Record as Recorder, Slider } from './fields.tsx';
import { type Library, Pick, capOf, madeOf, saidOf } from './actions.tsx';
import { Picture } from './Picture.tsx';
import { BELOW, type Look } from './looks.ts';
import type { Turn } from '../../ui/src/model/scene.ts';

export interface Props {
  part: string;
  layer: Layer;
  looks: Record<string, Look>;
  legends?: 'printed' | 'assigned';
  onLook(part: string, look: Look): void;
  /** a setting of this part that isn't in its look */
  keep: Keep;
  library: Library;
  /** how a trackball is set on this layer */
  ballOf(part: string): BallSettings;
  onPart(part: string): void;
  onClose(): void;
}

export interface BallSettings {
  mode?: string | undefined;
  speeds?: { Scroll: number; Pointer: number } | undefined;
}

const BLACK = '#0c0d0f';
/** What the keyboard itself shows on this layer. */
export const shownOn = (layer: Layer) => ({ screen: layer.screen, fins: finsOf(layer) });

function Sheet({ part, title, sub, className, children, onReset, onClose }: {
  part: string; title: ReactNode; sub: string; className: string; children: ReactNode; onReset(): void; onClose(): void;
}) {
  useEffect(() => {
    const key = (event: KeyboardEvent) => event.key === 'Escape' && onClose();
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [onClose]);
  return (
    <div className={`sheet ${className}`} role="dialog" aria-label={titleOf(part)}>
      <header className="sheet-title">
        <span className="grow" />
        <div><h1>{title}</h1><small>{sub}</small></div>
        <span className="grow end">
          <Button look="danger" isSmall className="reset" onClick={onReset}>Reset to default</Button>
          <Button look="plain" aria-label="Close" title="Close (Esc)" onClick={onClose}>✕</Button>
        </span>
      </header>
      {children}
    </div>
  );
}

/** A key, a paddle or one of the dpad's five. */
function KeyEditor({ part, layer, looks, legends, keep, library, onLook, onPart, onClose }: Props) {
  const own = looks[part] ?? { text: '', led: null };
  const [held, setHeld] = keep<string | null>('held', null);
  const [on, setOn] = useState<'tap' | 'hold'>('tap');
  /** a keycode of the user's own says itself what a hold does */
  const isOwn = !!madeOf(library, own.text);
  const below = madeOf(library, own.text)?.led ?? BELOW;
  const [haptic, setHaptic] = keep<string | null>('haptic', null);
  const isPad = part.includes('DPAD');
  const value = on === 'tap' ? own.text : held;
  const set = (it: string) => (on === 'tap' ? onLook(part, { ...own, isBelow: false, text: it }) : setHeld(it));
  const reset = () => (setHeld(undefined), setHaptic(undefined), setOn('tap'), onLook(part, made(layer.name)[part] ?? { text: '', led: null }));
  return (
    <Sheet part={part} title={capOf(library, own.text) || 'None'} sub={`${titleOf(part)} · ${layer.name} · ${saidOf(library, own.text)}${held && !isOwn ? `. Hold: ${saidOf(library, held)}` : ''}`} className="key-sheet" onReset={reset} onClose={onClose}>
      <div className="left"><Pick key={on} value={value} isHold={on === 'hold'} library={library} onSet={set} /></div>
      <div className="taphold" role="group" aria-label="Tap and hold">
        <button type="button" className={names({ on: on === 'tap' })} onClick={() => setOn('tap')}><small>{held && !isOwn ? 'Tap' : 'Key'}</small><b>{capOf(library, own.text) || 'None'}</b></button>
        {!isOwn && <span className="term"><i /></span>}
        {!isOwn && <button type="button" className={names({ on: on === 'hold', unset: !held })} onClick={() => setOn('hold')}><small>Hold</small><b>{held ?? '+'}</b></button>}
        <Recorder onPick={set} />
        {on === 'hold' && held && <p className="under-spots"><Button isSmall onClick={() => setHeld(null)}>Remove hold</Button></p>}
      </div>
      <div className="stage">
        <Picture {...shownOn(layer)} label={titleOf(part)} part={part} looks={{ ...looks, [part]: { ...own, led: own.led ?? madeOf(library, own.text)?.led ?? null } }} background={BLACK} {...(legends && { legends })} {...(isPad && { onPick: (one: string) => one.startsWith(part.slice(0, 6)) && onPart(one) })} />
      </div>
      <div className="right">
        {!part.includes('PADDLE') && !part.endsWith('PRESS') && <Colours value={own.led} below={below} onSet={(led) => onLook(part, { ...own, isBelow: false, led })} />}
        {!part.includes('PADDLE') && !part.endsWith('PRESS') && <Animation value={own} onSet={(it) => onLook(part, { ...own, isBelow: false, ...it })} />}
        <Haptic value={haptic} onSet={setHaptic} />
      </div>
    </Sheet>
  );
}

type Side = Look & { haptic: string | null };

function EncoderEditor({ part, layer, looks, keep, onLook, onClose }: Props) {
  const own = looks[part] ?? { text: '', led: null };
  const first = (): Record<'left' | 'right', Side> => {
    const [left = '', right = ''] = (made(layer.name)[part]?.text ?? '').split(' / ');
    return { left: { text: left, led: '#ff8000', haptic: null }, right: { text: right, led: '#00ffff', haptic: null } };
  };
  const [sides, setSides] = keep('sides', first());
  const [turn, setTurn] = useState<Turn>(null);
  const [open, setOpen] = useState<Turn>(null);
  const [shows, setShows] = keep('shows', 'Direction');
  const side = (which: 'left' | 'right') => {
    const it = sides[which];
    const set = (some: Partial<Side>) => setSides({ ...sides, [which]: { ...it, ...some } });
    const code = codeOf(it.text);
    return (
      <div className={`${which} turn-side ${turn === which ? 'on' : ''}`} onPointerEnter={() => setTurn(which)} onPointerLeave={() => setTurn(null)}>
        <Box title={which === 'left' ? 'Turn left' : 'Turn right'} className="action">
          {open === which
            ? <Codes value={it.text} onPick={({ cap }) => (set({ text: cap }), setOpen(null))} onClose={() => setOpen(null)} isFocused />
            : (
              <div className="inline">
                <button type="button" className="code" title="Search or type a keycode" onClick={() => setOpen(which)}><b>{code.cap}</b><span>{code.title}</span></button>
                <Recorder onPick={(cap) => set({ text: cap })} />
              </div>
            )}
        </Box>
        <Colours value={it.led} below={own.led ?? BELOW} onSet={(led) => set({ led })} isSmall />
        <Animation value={it} onSet={set} />
        <Haptic value={it.haptic} onSet={(haptic) => set({ haptic })} isSmall />
      </div>
    );
  };
  const shown: Look = turn ? { ...sides[turn], led: sides[turn].led ?? own.led } : own;
  const turnOf = (one: string | null): Turn => (one === 'turn-left' ? 'left' : one === 'turn-right' ? 'right' : null);
  return (
    <Sheet part={part} title={titleOf(part)} sub={layer.name} className="encoder-sheet" onReset={() => (setSides(undefined), setShows(undefined), onLook(part, made(layer.name)[part]!))} onClose={onClose}>
      {side('left')}
      <div className="middle">
        <Colours title="Colour at rest" value={own.led} below={BELOW} onSet={(led) => onLook(part, { ...own, isBelow: false, led })} isSmall />
        <div className="abreast">
          <Animation title="Animation at rest" value={own} onSet={(it) => onLook(part, { ...own, isBelow: false, ...it })} />
          <Box title="Turn display"><Segments label="Turn display" options={['Direction', 'Meter'].map((one) => ({ value: one, title: one }))} on={shows} onPick={setShows} /></Box>
        </div>
        <div className="stage">
          <Picture {...shownOn(layer)} label={titleOf(part)} part={part} looks={{ ...looks, [part]: shown }} turn={turn} background={BLACK} onHover={(one) => setTurn(turnOf(one))} onPick={(one) => setOpen(turnOf(one))} />
        </div>
      </div>
      {side('right')}
    </Sheet>
  );
}

/** From slow to fast, evenly for the eye: twice as fast is always as far along. */
const [SLOW, FAST] = [100, 12000];
const along = (cpi: number) => Math.log(cpi / SLOW) / Math.log(FAST / SLOW);
const cpiAt = (part: number) => Math.round((SLOW * (FAST / SLOW) ** part) / 100) * 100;
type Mode = 'Scroll' | 'Pointer' | 'Off';
/** Each speed's arc beside the ball, from its slow end at the bottom to its fast one at the top, in degrees. */
const ARCS = { Scroll: [174, 99], Pointer: [6, 81] } as const;
const point = (degrees: number) => [150 + 118 * Math.cos((degrees * Math.PI) / 180), 136 - 118 * Math.sin((degrees * Math.PI) / 180)].map((n) => n.toFixed(1)).join(' ');

function BallEditor({ part, layer, looks, keep, onClose }: Props) {
  const isLeft = part.startsWith('L');
  const [mode, setMode] = keep<Mode>('mode', isLeft ? 'Scroll' : 'Pointer');
  const [speeds, setSpeeds] = keep('speeds', { Scroll: 400, Pointer: 1600 });
  const [step, setStep] = keep('step', 12);
  const [flips, setFlips] = keep<string[]>('flips', []);
  const [isAuto, setAuto] = keep('auto', true);
  const [wait, setWait] = keep('wait', 650);
  const turn = (one: string) => setFlips(flips.includes(one) ? flips.filter((it) => it !== one) : [...flips, one]);
  const reset = () => [setMode, setSpeeds, setFlips, setAuto, setWait, setStep].forEach((set) => set(undefined));
  const slide = (which: 'Scroll' | 'Pointer') => (event: React.PointerEvent<SVGGElement>) => {
    if (event.type === 'pointermove' && !event.buttons) return;
    const box = event.currentTarget.ownerSVGElement!.getBoundingClientRect();
    const scale = box.width / 300;
    const a = (Math.atan2(136 - (event.clientY - box.top) / scale, (event.clientX - box.left) / scale - 150) * 180) / Math.PI;
    const [slow, fast] = ARCS[which];
    // under the ball's middle is still its slow end
    const degrees = a < -90 ? a + 360 : a;
    setSpeeds({ ...speeds, [which]: cpiAt(Math.max(0, Math.min(1, (degrees - slow) / (fast - slow)))) });
  };
  const arc = (which: 'Scroll' | 'Pointer') => {
    const [slow, fast] = ARCS[which];
    const at = slow + (fast - slow) * along(speeds[which]);
    const [x, y] = point(at).split(' ');
    const sweep = which === 'Scroll' ? 1 : 0;
    return (
      <g className={names({ arc: true, resting: mode !== which })} onPointerDown={(event) => (event.currentTarget.setPointerCapture(event.pointerId), slide(which)(event))} onPointerMove={slide(which)}>
        <path className="wide" d={`M${point(slow)} A118 118 0 0 ${sweep} ${point(fast)}`} />
        <path className="track" d={`M${point(slow)} A118 118 0 0 ${sweep} ${point(fast)}`} />
        <path className="done" d={`M${point(slow)} A118 118 0 0 ${sweep} ${point(at)}`} />
        <circle cx={x} cy={y} r="7" />
      </g>
    );
  };
  const speed = (which: 'Scroll' | 'Pointer') => (
    <label className={names({ speed: true, resting: mode !== which })}>
      {which === 'Scroll' ? 'Scroll speed' : 'Pointer speed'}
      <b>{speeds[which].toLocaleString('en')} <small>CPI</small></b>
      <input type="range" aria-label={`${which} speed`} min={0} max={100} value={Math.round(along(speeds[which]) * 100)} onChange={({ target }) => setSpeeds({ ...speeds, [which]: cpiAt(Number(target.value) / 100) })} />
    </label>
  );
  return (
    <Sheet part={part} title={titleOf(part)} sub={layer.name} className="ball-sheet" onReset={reset} onClose={onClose}>
      <div className="modes" role="radiogroup" aria-label="Controls">
        {(['Scroll', 'Pointer', 'Off'] as const).map((one) => <Button key={one} className="wide" role="radio" aria-checked={mode === one} isOn={mode === one} onClick={() => setMode(one)}>{one}</Button>)}
      </div>
      <div className="abreast">
        <Box title="Mouse layer" className="auto">
          <label className="check"><input type="checkbox" checked={isAuto} onChange={() => setAuto(!isAuto)} /> Turn on automatically</label>
          <Slider title="Turn off after" value={wait} least={100} most={10000} step={50} unit="ms" onSet={setWait} />
        </Box>
        <Box title="Scrolling" className="auto"><Slider title="Distance per step" value={step} least={1} most={64} step={1} unit="" onSet={setStep} /></Box>
      </div>
      <div className="flips">
        {['Invert horizontal', 'Invert vertical', 'Rotate 90°'].map((title) => <Button key={title} className="wide" isOn={flips.includes(title)} aria-pressed={flips.includes(title)} onClick={() => turn(title)}>{title}</Button>)}
      </div>
      <div className="dial">
        <div className="ball">
          <Picture {...shownOn(layer)} label={titleOf(part)} part={part} looks={looks} roll={mode === 'Off' ? 0 : along(speeds[mode])} background={null} />
          <svg viewBox="0 0 300 170" aria-hidden="true">{arc('Scroll')}{arc('Pointer')}</svg>
        </div>
        {speed('Scroll')}
        {speed('Pointer')}
      </div>
    </Sheet>
  );
}

/** The wing's led panel: its logo, and the slots around that. It has colours and nothing else. */
function PanelEditor({ part, layer, looks, onLook, onClose }: Props) {
  const first = made(layer.name);
  const colour = (which: 'LOGO' | 'SURROUND', title: string) => {
    const key = `${part}_${which}`;
    return <Colours title={title} value={looks[key]!.led} below={BELOW} onSet={(led) => onLook(key, { ...looks[key]!, isBelow: false, led })} />;
  };
  return (
    <Sheet part={part} title={`${titleOf(part)} LED panel`} sub={layer.name} className="panel-sheet" onReset={() => ['LOGO', 'SURROUND'].forEach((one) => onLook(`${part}_${one}`, first[`${part}_${one}`]!))} onClose={onClose}>
      <div className="abreast">{colour('LOGO', 'Logo')}{colour('SURROUND', 'Around the logo')}</div>
      <div className="stage"><Picture {...shownOn(layer)} label={titleOf(part)} part={part} looks={looks} background={BLACK} /></div>
    </Sheet>
  );
}

/** What a layer has of its own. Its name and colour show on the keyboard's screen and fins, so that's where the camera goes. */
function LayerEditor({ part, layer, looks, keep, onPart, onClose, ballOf }: Props) {
  const { screen, colour: first } = LAYERS.find(({ name }) => name === layer.name)!;
  const isMouse = layer.name === 'MOUSE';
  const [label, setLabel] = keep<string>('label', '');
  const [colour, setColour] = keep<string | null>('colour', first);
  const [animation, setAnimation] = keep<Pick<Look, 'animation' | 'period' | 'depth' | 'second'>>('animation', {});
  const [apps, setApps] = keep<string[]>('apps', layer.isApp ? [layer.when] : []);
  const [page, setPage] = keep<string>('page', '');
  const [haptics, setHaptics] = keep<Record<string, string>>('haptics', {});
  const [trigger, setTrigger] = keep('trigger', TRIGGERS[0]!);
  const pick = (title: string) => (
    <label className="pair" key={title}>{title}
      <select className="field-text" value={haptics[title] ?? ''} onChange={({ target }) => setHaptics({ ...haptics, [title]: target.value })}>
        <option value="">Default: {HAPTICS[0]}</option>
        {HAPTICS.map((one) => <option key={one}>{one}</option>)}
      </select>
    </label>
  );
  const ball = (side: 'L' | 'R', title: string) => {
    const { mode = side === 'L' ? 'Scroll' : 'Pointer', speeds = { Scroll: 400, Pointer: 1600 } } = ballOf(`${side}_ball`);
    return <button type="button" className="code link" onClick={() => onPart(`${side}_ball`)}><b>{title}</b><span>{mode}{mode !== 'Off' && `, ${speeds[mode as 'Scroll'].toLocaleString('en')} CPI`}</span></button>;
  };
  return (
    <Sheet part={part} title={layer.name} sub="Layer settings" className="key-sheet layer-sheet" onReset={() => [setLabel, setColour, setAnimation, setApps, setPage, setHaptics, setTrigger].forEach((set) => set(undefined))} onClose={onClose}>
      <div className="left stack">
        <Box title="Active when" {...(!layer.isApp && { value: layer.when })}>
          {layer.isApp
            ? (
              <>
                <ul className="apps">{apps.map((one) => <li key={one}>{one}<span className="grow" /><Button look="plain" isSmall onClick={() => setApps(apps.filter((it) => it !== one))}>Remove</Button></li>)}</ul>
                <Button isSmall onClick={() => !apps.includes('example.com') && setApps([...apps, 'example.com'])}>Add app or site</Button>
              </>
            )
            : <p className="note">Set by firmware.</p>}
        </Box>
        {layer.isApp && <Box title="Shortcuts page"><input className="field-text" aria-label="Shortcuts page" placeholder="https://…" value={page} onChange={({ target }) => setPage(target.value || undefined)} /></Box>}
        <Box title="Name on keyboard screen">
          <input className="field-text" aria-label="Name on keyboard screen" maxLength={8} placeholder={isMouse ? layer.name : screen} value={label} onChange={({ target }) => setLabel(target.value || undefined)} />
          {isMouse && <p className="note">The screen keeps the name of the layer below while this one is on.</p>}
        </Box>
        <Box title="Trackballs"><div className="stack">{ball('L', 'Left')}{ball('R', 'Right')}</div></Box>
        {layer.isApp && <div className="inline"><Button isSmall>Copy to another app...</Button><Button isSmall look="danger">Delete layer</Button></div>}
      </div>
      <div className="stage"><Picture {...shownOn(layer)} label="The keyboard’s screen and fins" part={part} looks={looks} background={BLACK} /></div>
      <div className="right">
        <Colours value={colour} below="#ffffff" onSet={setColour} />
        <Animation value={animation} onSet={setAnimation} />
        <Box title="Haptics">
          <div className="stack">
            {pick('Keys')}
            <div className="pair">Keys trigger on<Segments label="Keys trigger on" options={TRIGGERS.map((one) => ({ value: one, title: one }))} on={trigger} onPick={setTrigger} /></div>
            {['Ring encoders', 'Upper encoders', 'Lower encoders'].map(pick)}
          </div>
        </Box>
      </div>
    </Sheet>
  );
}

export function Editor(props: Props) {
  const { part } = props;
  if (part.endsWith('_LAYER')) return <LayerEditor key={props.layer.name} {...props} />;
  if (part.endsWith('_PANEL')) return <PanelEditor key={part} {...props} />;
  if (part.endsWith('_ball')) return <BallEditor key={part} {...props} />;
  if (/RING|TOP/.test(part)) return <EncoderEditor key={part} {...props} />;
  return <KeyEditor key={part.replace(/_DPAD_.*/, '')} {...props} />;
}
