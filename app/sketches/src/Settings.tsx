// The Settings page as round 8 of the review has it. What's here is the computer's, so there's nothing to save to the keyboard.

import { type CSSProperties, useState } from 'react';

import { Button, Segments, names } from '../../ui/src/controls.tsx';
import { type Palette, type Theme, namesFor } from '../../ui/src/theme/format.ts';
import { PARTS, plain } from '../../ui/src/theme/palette.ts';
import { FIRST_COLOURS, themesWith } from '../../ui/src/theme/wear.ts';
import { Box } from './fields.tsx';
import { TABS } from './Window.tsx';

const ALL = themesWith(null);
const PAGES = ['General', 'Appearance', 'Data'];

export function Settings({ start = 'General' }: { start?: string }) {
  const [page, setPage] = useState(start);
  return (
    <div className="frame app devices whole">
      <div className="bar"><b>Arc Host</b><span className="state">Connected</span><nav>{TABS.map((one) => <span key={one} className={one === 'Settings' ? 'on' : ''}>{one}</span>)}</nav></div>
      <header className="strip"><div className="which"><Segments isTabs label="Pages" options={PAGES.map((one) => ({ value: one, title: one }))} on={page} onPick={setPage} /></div></header>
      <main>
        <div className="things" hidden={page !== 'General'}><General /></div>
        <div className="things" hidden={page !== 'Appearance'}><Appearance /></div>
        <div className="things" hidden={page !== 'Data'}><Data /></div>
      </main>
    </div>
  );
}

function Check({ title, isFirst = true }: { title: string; isFirst?: boolean }) {
  const [isOn, setOn] = useState(isFirst);
  return <label className="check"><input type="checkbox" checked={isOn} onChange={() => setOn(!isOn)} /> {title}</label>;
}

function General() {
  const [runs, setRuns] = useState(true);
  const [isAllowed, setAllowed] = useState(false);
  const row = (title: string, words: string, is: boolean, onAllow?: () => void) => (
    <li><b>{title}</b><span className="note">{words}</span>{is ? <span className="state ready">Allowed</span> : <span className="inline"><span className="state">Not allowed</span><Button isSmall onClick={onAllow}>Allow…</Button></span>}</li>
  );
  return (
    <>
      <Box title="Service" value={runs ? 'Running' : 'Stopped'}>
        <div className="inline">
          <Button disabled={runs} onClick={() => setRuns(true)}>Start</Button><Button disabled={!runs} onClick={() => setRuns(false)}>Stop</Button><Button disabled={!runs}>Restart</Button>
          <Check title="Start at login" />
        </div>
      </Box>
      <Box title="Updates">
        <p className="facts" title="Built 2026-12-31 20:11:02 (abc1234)">0.3.0, up to date</p>
        <div className="inline"><Button>Check now</Button><Check title="Check daily" /><span className="grow" /><Button>Install from file…</Button></div>
      </Box>
      <Box title="Permissions">
        <ul className="lines rights">
          {row('Chrome', 'Layers for sites, Google Meet', true)}
          <li><b>Google Meet</b><span className="note">In Chrome: View &gt; Developer &gt; Allow JavaScript from Apple Events</span><span /></li>
          {row('Accessibility', isAllowed ? 'Mute and camera keys in Zoom, Teams, Slack' : 'Mute and camera keys in Zoom, Teams, Slack. System Settings > Privacy & Security > Accessibility: turn on Arc Host.', isAllowed, () => setAllowed(true))}
        </ul>
      </Box>
    </>
  );
}

/** A small window in a theme's own colours, font and corners. */
function Small({ theme, palette, mode }: { theme: Theme; palette: Palette; mode: 'light' | 'dark' }) {
  const all = namesFor(theme, palette, mode, FIRST_COLOURS);
  const style = Object.fromEntries(Object.entries(all).map(([name, value]) => [`--${name}`, value])) as CSSProperties;
  return <span className="small-window" style={style} aria-hidden><i><b>Aa</b></i><span><em /><em /><u /></span></span>;
}

function Appearance() {
  const [theme, setTheme] = useState(ALL.themes[0]!);
  const [mode, setMode] = useState<'auto' | 'light' | 'dark'>('auto');
  const own = (of: Theme) => of.palettes.flatMap((key) => ALL.palettes.find((one) => one.key === key) ?? []);
  const [picked, setPicked] = useState<string | null>(null);
  const [stars, setStars] = useState(['app:keyboard']);
  const [isAll, setAll] = useState(false);
  const its = own(theme);
  const on = ALL.palettes.find(({ key }) => key === picked) ?? its[0]!;
  // the theme's own first
  const shown = [...its, ...ALL.palettes.filter((one) => !its.includes(one))].filter((one) => isAll || its.includes(one) || stars.includes(one.key) || one === on);
  const shade = mode === 'dark' ? 'dark' : 'light';
  return (
    <>
      <Box title="Theme">
        <div className="themes" role="radiogroup" aria-label="Theme">
          {ALL.themes.map((one) => (
            <button key={one.id} type="button" role="radio" aria-checked={one === theme} className={names({ theme: true, on: one === theme })} onClick={() => (setTheme(one), setPicked(null))}>
              <Small theme={one} palette={one === theme ? on : own(one)[0]!} mode={shade} /><span>{one.name}</span>
            </button>
          ))}
        </div>
      </Box>
      <Box title="Mode"><Segments label="Mode" options={(['auto', 'light', 'dark'] as const).map((value) => ({ value, title: { auto: 'Auto', light: 'Light', dark: 'Dark' }[value] }))} on={mode} onPick={setMode} /></Box>
      <Box title="Palette" value={on.name}>
        <ul className="picks">
          {shown.map((one) => {
            const colours = plain(one.colours, FIRST_COLOURS);
            return (
              <li key={one.key}>
                <button type="button" className={names({ pick: true, on: one === on })} onClick={() => setPicked(one.key)}><span className="tints">{PARTS.map(({ part }) => colours[part] && <i key={part} style={{ background: colours[part] }} />)}</span>{one.name}</button>
                {!its.includes(one) && <button type="button" className="star" aria-pressed={stars.includes(one.key)} title={stars.includes(one.key) ? 'Remove the star' : 'Star it'} onClick={() => setStars(stars.includes(one.key) ? stars.filter((it) => it !== one.key) : [...stars, one.key])}>{stars.includes(one.key) ? '★' : '☆'}</button>}
              </li>
            );
          })}
        </ul>
        <div className="add"><Button isSmall look="plain" onClick={() => setAll(!isAll)}>{isAll ? 'Show starred' : 'Show all…'}</Button><Button isSmall>Copy and edit…</Button></div>
      </Box>
    </>
  );
}

const SIZES = [50, 100, 250];
function Storage({ title, used, onDelete }: { title: string; used: number; onDelete?(): void }) {
  const [most, setMost] = useState(250);
  const [isSure, setSure] = useState(false);
  const now = Math.min(used, most);
  return (
    <Box title={title} value={`${now.toFixed(1)} MB`}>
      <progress value={now} max={most} aria-label={title} />
      <div className="inline">
        <span>Max size</span>
        <Segments label={`Max size, ${title}`} options={SIZES.map((value) => ({ value, title: `${value} MB` }))} on={most} onPick={setMost} />
        <span className="grow" />
        {onDelete && (isSure ? <><Button look="danger" onClick={() => (onDelete(), setSure(false))}>Delete</Button><Button onClick={() => setSure(false)}>Cancel</Button></> : <Button disabled={!used} onClick={() => setSure(true)}>Delete logs…</Button>)}
      </div>
    </Box>
  );
}

function Data() {
  const [folders, setFolders] = useState<Record<string, string | null>>({ Backups: '~/Documents/keyboard-backups', Firmware: null });
  const [logs, setLogs] = useState(50.3);
  return (
    <>
      <Box title="Folders">
        <ul className="lines rights">
          {Object.entries(folders).map(([title, path]) => (
            <li key={title}>
              <b>{title}</b><span className="note">{path ?? 'Not set'}</span>
              <span className="inline"><Button isSmall onClick={() => setFolders({ ...folders, [title]: title === 'Firmware' ? '~/git/qmk_firmware' : '~/Documents/keyboard-backups' })}>Choose…</Button><Button isSmall disabled={!path}>Open</Button><Button isSmall disabled={!path} onClick={() => setFolders({ ...folders, [title]: null })}>Remove</Button></span>
            </li>
          ))}
        </ul>
      </Box>
      <Storage title="Metrics storage total" used={88.4} />
      <Storage title="Log storage total" used={logs} onDelete={() => setLogs(0)} />
    </>
  );
}
