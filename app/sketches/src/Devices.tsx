// The Devices page as round 4 of the review has it, and a tab for whoever builds firmware. Nothing here is installed on anything.

import { type ReactNode, useEffect, useState } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { Box, Haptic, Slider } from './fields.tsx';
import { TRIGGERS } from './data.ts';
import { useHistory } from './history.ts';
import { Saving, TABS } from './Window.tsx';

interface Device { id: string; name: string; state: string; firmware: string; builds: string[]; usb?: 'left' | 'right' }
const DEVICES: Device[] = [
  { id: 'A0000000', name: 'ArcBoard mk22', state: 'Active', firmware: '6.12.0', builds: ['6.13.0', '6.12.0', '6.11.0'], usb: 'left' },
  { id: 'B0000000', name: 'ArcBoard mk22', state: 'Not active', firmware: '6.13.0', builds: ['6.13.0', '6.12.0', '6.11.0'], usb: 'right' },
  { id: 'C0000000', name: 'ArcPedals mk2', state: 'Connected', firmware: '1.7.0', builds: ['2.2.0', '1.7.0'] },
  { id: 'wled', name: 'WLED', state: 'Not set up', firmware: '', builds: [] },
  { id: 'new', name: 'New board', state: '', firmware: '', builds: [] },
];
const BUILT: Record<string, string> = { '6.13.0': 'Dec 31', '6.12.0': 'Dec 30, tested', '6.11.0': 'Dec 29, tested', '2.2.0': 'Dec 28', '1.7.0': 'Dec 20, tested' };
const isOlder = (one: string, than: string) => one.localeCompare(than, 'en', { numeric: true }) < 0;

/** `prompt` is for whoever sits there, and waits for them. */
interface Step { title: string; prompt?: string }
const half = (side: string): Step[] => [{ title: `Bootloader, ${side} half` }, { title: `Flash, ${side} half` }];
const KEYBOARD: Step[] = [{ title: 'Back up settings' }, ...half('left'), ...half('right'), { title: 'Verify' }];
const PEDALS: Step[] = [{ title: 'Bootloader, left foot', prompt: 'Double-press BOOT on the left foot.' }, { title: 'Flash, left foot' }, { title: 'Bootloader, right foot', prompt: 'Double-press BOOT on the right foot.' }, { title: 'Flash, right foot' }];
const BARE: Step[] = [{ title: 'Connect', prompt: 'Plug in the new board. Hold BOOT, press and release RESET, then release BOOT.' }, { title: 'Check that it’s empty' }, { title: 'Flash bootloader' }, { title: 'Flash firmware' }];

/** `ask` comes before it, for the second of the two clicks that it takes. */
interface Run { ask: string; button: string; title: string; steps: Step[]; done: string; onDone?(): void }

/** All of the page, as it's nothing to have running unseen. */
function Running({ run, onClose }: { run: Run; onClose(): void }) {
  const [isBegun, setBegun] = useState(false);
  const [at, setAt] = useState(0);
  const step = run.steps[at];
  useEffect(() => {
    if (!isBegun || !step || step.prompt) return;
    const timer = setTimeout(() => setAt(at + 1), 1600);
    return () => clearTimeout(timer);
  }, [at, step, isBegun]);
  const { onDone } = run;
  const isDone = !step;
  useEffect(() => {
    if (isDone) onDone?.();
    // once, when it's there
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isDone]);
  if (!isBegun) {
    return (
      <section className="running" aria-label={run.ask}>
        <h1>{run.ask}</h1>
        <div className="ends middle"><Button onClick={onClose}>Cancel</Button><Button look="main-one" onClick={() => setBegun(true)}>{run.button}</Button></div>
      </section>
    );
  }
  return (
    <section className="running" aria-label={run.title}>
      <h1>{step ? run.title : run.done}</h1>
      <ol>
        {run.steps.map(({ title }, i) => <li key={title} aria-current={i === at ? 'step' : undefined} className={names({ done: i < at, at: i === at })}>{title}</li>)}
      </ol>
      {step?.prompt && <p className="prompt" role="status"><b>Action needed</b>{step.prompt}</p>}
      {step && !step.prompt && <progress aria-label={step.title} />}
      {step && !step.prompt && at > 0 && <p className="note" role="status">Leave the cable plugged in.</p>}
      <div className="ends">
        {step?.prompt && <Button onClick={() => setAt(at + 1)}>Sketch only: done that</Button>}
        {step ? at === 0 && <Button onClick={onClose}>Cancel</Button> : <Button look="main-one" onClick={onClose}>Done</Button>}
      </div>
    </section>
  );
}

export function Devices({ start = 'Devices' }: { start?: 'Devices' | 'Developer' }) {
  const [tab, setTab] = useState<string>(start);
  const [id, setId] = useState(DEVICES[0]!.id);
  const [page, setPage] = useState('Firmware');
  const [work, setWork] = useState('Build');
  const [run, setRun] = useState<Run | null>(null);
  const [has, setHas] = useState(Object.fromEntries(DEVICES.map((one) => [one.id, one.firmware])));
  const history = useHistory('Devices', () => {});
  const { now, change } = history;
  const device = DEVICES.find((one) => one.id === id)!;
  const keep = <V,>(name: string, first: V): [V, (value: V | undefined) => void] => [(now[`${id}/${name}`] as V | undefined) ?? first, (value) => change((was) => ({ ...was, [`${id}/${name}`]: value }))];
  /** all but the hardware's, which says what's in the keyboard */
  const reset = () => change((was) => Object.fromEntries(Object.entries(was).filter(([key]) => !SETTINGS.some((one) => key === `${id}/${one}`))));
  const isDevices = tab === 'Devices';
  const pages = !device.firmware ? [] : device.usb ? ['Firmware', 'Config', 'Other'] : ['Firmware', 'Other'];
  const on = pages.includes(page) ? page : pages[0];
  const install = (version: string) => setRun({ ask: `Install ${version} on ${device.name} (${device.id})?`, button: isOlder(version, has[device.id]!) ? 'Install older version' : 'Install', title: `Installing ${version}`, steps: device.usb ? KEYBOARD : PEDALS, done: `${version} installed`, onDone: () => setHas((was) => ({ ...was, [device.id]: version })) });
  const item = (key: string, title: string, words: string, isOn: boolean, onClick: () => void) => (
    <button key={key} type="button" className={names({ layer: true, on: isOn })} disabled={!!run} onClick={onClick}><span><b>{title}</b><small>{words}</small></span></button>
  );
  return (
    <div className="frame app devices">
      <div className="bar">
        <b>Arc Host</b><span className="state">Connected</span>
        <nav>{[...TABS, 'Developer'].map((one) => <span key={one} className={one === tab ? 'on' : ''} {...(['Devices', 'Developer'].includes(one) && !run && { role: 'button', tabIndex: 0, onClick: () => setTab(one) })}>{one}</span>)}</nav>
      </div>
      <aside>
        {isDevices
          ? DEVICES.map((one) => item(one.id, !one.firmware ? one.name : `${one.name} (${one.id})`, one.state, one === device, () => setId(one.id)))
          : ['Build', 'Templates'].map((one) => item(one, one, '', one === work, () => setWork(one)))}
      </aside>
      <header className="strip">
        <div className="which">{(!isDevices || !pages.length || run) && <h1>{isDevices ? device.name : work}</h1>}{isDevices && pages.length > 0 && !run && <Segments isTabs label="Pages" options={pages.map((one) => ({ value: one, title: one }))} on={on!} onPick={setPage} />}</div>
        {isDevices ? <Saving {...history} /> : <span />}
      </header>
      <main>
        <div className="things" key={`${tab}${id}${on}${work}`}>
          {run ? <Running run={run} onClose={() => setRun(null)} />
            : !isDevices ? <Developer work={work} />
            : device.id === 'wled' ? <Wled keep={keep} />
            : device.id === 'new' ? <NewBoard onRun={setRun} />
            : on === 'Firmware' ? <Firmware device={device} has={has[device.id]!} saves={history} onInstall={install} keep={keep} />
            : on === 'Config' ? <Config device={device} keep={keep} onReset={reset} />
            : <Other device={device} has={has[device.id]!} />}
        </div>
      </main>
    </div>
  );
}

const SETTINGS = ['term', 'oneShot', 'hold', 'rightCpi', 'leftCpi', 'dragCpi', 'keys', 'ring', 'upper', 'lower', 'trigger'];
type Keep = <V>(name: string, first: V) => [V, (value: V | undefined) => void];

function Firmware({ device, has, saves: { saves, load }, onInstall, keep }: { device: Device; has: string; saves: ReturnType<typeof useHistory>; onInstall(version: string): void; keep: Keep }) {
  const newest = device.builds[0]!;
  const [template, setTemplate] = keep('template', '1.2.0');
  return (
    <>
      <Box title="Firmware" value={has === newest ? `${has}, up to date` : `${has} installed`}>
        <ul className="lines">
          {device.builds.map((one) => (
            <li key={one}>
              <b>{one}</b><span className="note">{BUILT[one]}</span>
              {one === has ? <span className="note">Installed</span> : isOlder(one, has) ? <Button isSmall className="careful" onClick={() => onInstall(one)}>Install older version</Button> : <Button isSmall look="main-one" onClick={() => onInstall(one)}>Install</Button>}
            </li>
          ))}
        </ul>
      </Box>
      {device.usb && template === '1.2.0' && (
        <Box title="Template" value="1.3.0 available">
          <ul className="lines"><li><b>1.3.0</b><span className="note">4 settings change. Yours are kept.</span><Button isSmall onClick={() => setTemplate('1.3.0')}>Update</Button></li></ul>
        </Box>
      )}
      {device.usb && (
        <Box title="Backups">
          <ul className="lines tall">
            {saves.map(({ at, kept }, i) => <li key={at.getTime()}><b>{at.toLocaleString(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', second: '2-digit' })}</b><span className="note">{i ? '' : 'Current'}</span>{i > 0 && <Button isSmall onClick={() => load(kept)}>Load</Button>}</li>)}
          </ul>
        </Box>
      )}
    </>
  );
}

const MOTORS = ['Vybronics VG0832012 (LRA)', '10 mm coin, 3 V (ERM)'];

function Config({ device, keep, onReset }: { device: Device; keep: Keep; onReset(): void }) {
  const [page, setPage] = useState('General');
  const slider = (name: string, title: string, first: number, least: number, most: number, step: number, unit: string) => {
    const [value, set] = keep(name, first);
    return <Slider key={name} title={title} value={value} least={least} most={most} step={step} unit={unit} onSet={set} />;
  };
  const pick = (name: string, title: string, options: string[], first: string) => {
    const [value, set] = keep(name, first);
    return <div className="pair" key={name}>{title}<Segments label={title} options={options.map((one) => ({ value: one, title: one }))} on={value} onPick={set} /></div>;
  };
  const [motor, setMotor] = keep('motor', MOTORS[0]!);
  const haptic = (name: string, title: string) => {
    const [value, set] = keep<string | null>(name, null);
    return <Haptic key={name} title={title} value={value} onSet={(one) => set(one ?? undefined)} isSmall />;
  };
  return (
    <>
      <div className="heads">
        <Segments isTabs label="Config" options={['General', 'Haptic'].map((one) => ({ value: one, title: one }))} on={page} onPick={setPage} />
        <Button isSmall className="reset" onClick={onReset}>Reset to default</Button>
      </div>
      {page === 'General' ? (
        <>
          {device.usb === 'left' && <p className="prompt">USB is on the left half. Use the right half for best trackball performance.</p>}
          <div className="side-by-side">
            <Box title="Tapping">
              {slider('term', 'Tapping term', 225, 100, 500, 5, 'ms')}
              {slider('oneShot', 'One-shot timeout', 2000, 0, 10000, 50, 'ms')}
              {pick('hold', 'Permissive hold', ['On', 'Off'], 'Off')}
            </Box>
            <Box title="Trackball">
              {slider('rightCpi', 'Pointer CPI', 500, 100, 12000, 100, '')}
              {slider('leftCpi', 'Scroll CPI', 100, 100, 12000, 100, '')}
              {slider('dragCpi', 'Drag scroll CPI', 100, 100, 12000, 100, '')}
            </Box>
          </div>
        </>
      ) : (
        <>
          <div className="four">{haptic('keys', 'Keys')}{haptic('ring', 'Ring')}{haptic('upper', 'Upper encoder')}{haptic('lower', 'Lower encoder')}</div>
          <div className="side-by-side">
            <Box title="Feedback">{pick('trigger', 'Keys trigger on', TRIGGERS, 'Press')}</Box>
          </div>
          <h2 className="part">Hardware</h2>
          <div className="side-by-side">
            <Box title="Motor">
              <select className="field-text" aria-label="Motor" value={motor} onChange={({ target }) => setMotor(target.value)}>{MOTORS.map((one) => <option key={one}>{one}</option>)}</select>
            </Box>
            {motor === MOTORS[0] ? (
              <Box title="Tuning">
                {slider('rated', 'Rated voltage', 1800, 500, 1800, 50, 'mV')}
                {slider('peak', 'Peak voltage', 1850, 500, 1850, 50, 'mV')}
                {slider('resonance', 'Resonance frequency', 235, 140, 300, 1, 'Hz')}
                {pick('brake', 'Brake factor', ['1×', '2×', '3×', '4×', '6×', '8×', '16×', 'Off'], '4×')}
                {pick('gain', 'Loop gain', ['Low', 'Medium', 'High', 'Very high'], 'Medium')}
              </Box>
            ) : (
              <Box title="Tuning">
                {slider('volts', 'Rated voltage', 3000, 1000, 3000, 50, 'mV')}
                {slider('overdrive', 'Overdrive time offset', 0, -100, 100, 5, 'ms')}
                {slider('braking', 'Brake time offset', 0, -100, 100, 5, 'ms')}
                {pick('spinUp', 'Rise time', ['40-60 ms', '60-80 ms', '100-140 ms', '140+ ms'], '40-60 ms')}
              </Box>
            )}
          </div>
        </>
      )}
    </>
  );
}

function Other({ device, has }: { device: Device; has: string }) {
  const [demo, setDemo] = useState<string | null>(null);
  useEffect(() => {
    if (!demo) return;
    const stop = () => setDemo(null);
    window.addEventListener('keydown', stop);
    return () => window.removeEventListener('keydown', stop);
  }, [demo]);
  const row = (title: string, left: ReactNode, right: ReactNode) => <tr><th>{title}</th><td>{left}</td><td>{right}</td></tr>;
  const [one, other] = device.usb ? ['Left half', 'Right half'] : ['Left foot', 'Right foot'];
  return (
    <>
      {device.usb && (
        <Box title="Demo">
          <div className="add">{['All animations', 'Rainbow wave'].map((it) => <Button key={it} isOn={demo === it} aria-pressed={demo === it} onClick={() => setDemo(demo === it ? null : it)}>{it}</Button>)}</div>
        </Box>
      )}
      <Box title="About">
        <table className="facts-table">
          <thead><tr><th /><th>{one}</th><th>{other}</th></tr></thead>
          <tbody>
            {row('Firmware', has, has)}
            {row('Serial', device.id, device.id.replace(/0$/, '1'))}
            {row('USB', device.usb === 'right' ? '' : 'Connected', device.usb === 'right' ? 'Connected' : '')}
          </tbody>
        </table>
      </Box>
    </>
  );
}

function Wled({ keep }: { keep: Keep }) {
  const [address, setAddress] = keep('address', '');
  const [found, setFound] = useState<'looking' | string[] | null>(null);
  const find = () => (setFound('looking'), void setTimeout(() => setFound(['wled-desk.local', 'wled-shelf.local']), 1200));
  return (
    <Box title="Address">
      <div className="inline">
        <input className="field-text" aria-label="Address" placeholder="wled-desk.local" value={address} onChange={({ target }) => setAddress(target.value)} />
        <Button disabled={found === 'looking'} onClick={find}>{found === 'looking' ? 'Searching...' : 'Find WLED'}</Button>
        <Button disabled={!address}>Test</Button><Button disabled={!address}>Open</Button>
      </div>
      {Array.isArray(found) && <ul className="picks">{found.map((one) => <li key={one}><button type="button" className={names({ pick: true, on: one === address })} onClick={() => setAddress(one)}>{one}</button></li>)}</ul>}
    </Box>
  );
}

const KINDS = [{ name: 'ArcBoard mk22', next: '6.14.0', template: '1.2.0' }, { name: 'ArcPedals mk2', next: '2.3.0', template: '1.1.0' }];

/** Looking after a board, so it's with the devices. */
function NewBoard({ onRun }: { onRun(run: Run): void }) {
  const [firmware, setFirmware] = useState('6.13.0');
  return (
    <Box title="New board">
      <p>Use this to set up a new board. Process adds the bootloader and firmware.</p>
      <div className="inline">
        <select className="field-text" aria-label="Firmware" value={firmware} onChange={({ target }) => setFirmware(target.value)}>{['6.13.0', '6.12.0', '6.11.0'].map((one) => <option key={one}>{one}</option>)}</select>
        <Button look="main-one" onClick={() => onRun({ ask: `Set up a new board with ${firmware}?`, button: 'Start', title: 'Setting up a new board', steps: BARE, done: 'New board ready' })}>Start</Button>
      </div>
    </Box>
  );
}

/** For who has the firmware's folder. Without that there's no such tab. */
function Developer({ work }: { work: string }) {
  const [building, setBuilding] = useState<string | null>(null);
  const [built, setBuilt] = useState<string[]>([]);
  useEffect(() => {
    if (!building) return;
    const timer = setTimeout(() => (setBuilt((was) => [...was, building]), setBuilding(null)), 2500);
    return () => clearTimeout(timer);
  }, [building]);
  const [versions, setVersions] = useState(Object.fromEntries(KINDS.map((one) => [one.name, one.template])));
  const [open, setOpen] = useState<string | null>(null);
  const [kind, setKind] = useState(0);
  const [note, setNote] = useState('');
  if (work === 'Build') {
    return KINDS.map(({ name, next }) => (
      <Box key={name} title={name} value={built.includes(name) ? `${next} built. Install it from Devices.` : ''}>
        <div className="add"><Button look="main-one" disabled={!!building} onClick={() => setBuilding(name)}>Build {next}</Button>{building === name && <Button onClick={() => setBuilding(null)}>Cancel</Button>}</div>
        {building === name && <pre className="output">{'Compiling: keymap.c\nCompiling: rgb_ledmaps.c\nLinking...'}</pre>}
      </Box>
    ));
  }
  return KINDS.map(({ name }) => {
    const [major, minor, patch] = versions[name]!.split('.').map(Number) as [number, number, number];
    const next = [`${major}.${minor}.${patch + 1}`, `${major}.${minor + 1}.0`, `${major + 1}.0.0`];
    return (
      <Box key={name} title={name} value={versions[name]!}>
        <div className="add"><Button title="Opens it on the Keyboard page, like a keyboard">Edit</Button><Button>Copy from device…</Button><Button isOn={open === name} onClick={() => setOpen(open === name ? null : name)}>New version…</Button></div>
        {open === name && (
          <div className="under wide">
            <Segments label="Version" options={next.map((title, value) => ({ value, title }))} on={kind} onPick={setKind} />
            <input className="field-text" placeholder="What changed" aria-label="What changed" value={note} onChange={({ target }) => setNote(target.value)} />
            <Button look="main-one" disabled={!note.trim()} onClick={() => (setVersions({ ...versions, [name]: next[kind]! }), setNote(''), setOpen(null))}>Create</Button>
          </div>
        )}
      </Box>
    );
  });
}
