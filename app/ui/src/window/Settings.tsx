// What's set for this computer. What's set for the keyboard is with the keyboard.

import { useCallback, useEffect, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Check, Segments } from '../controls.tsx';
import { sizeOf } from '../logs/read.ts';
import type { Login } from '../shell.ts';
import type { Allowed, Status } from '../types.ts';
import { alone } from '../words.ts';
import { Appearance } from './Appearance.tsx';
import type { Condition } from './conditions.ts';
import { Block, Page, State, Tabs } from './Page.tsx';

const TABS = ['General', 'Appearance', 'Data'] as const;
type Tab = (typeof TABS)[number];

/** The one that was open last, for as long as the window is there. */
let last: Tab = 'General';

export function SettingsPage() {
  const { service } = useStore();
  const isHere = service === 'here';
  const [tab, setTab] = useState(last);
  const pick = (tab: Tab) => setTab((last = tab));
  // the service keeps the rest
  const on = isHere ? tab : 'General';
  return (
    <Page isWhole tabs={<Tabs all={isHere ? [...TABS] : ['General']} on={on} onPick={pick} />}>
      {on === 'General' && <><Service /><Updates />{isHere && <Permissions />}</>}
      {on === 'Appearance' && <Appearance />}
      {on === 'Data' && <><Folders /><Space what="metrics" title="Metrics storage total" /><Space what="logs" title="Log storage total" /></>}
    </Page>
  );
}

/** Goes up each time that the user comes back to the window: they may have been in the computer's settings. */
function useReturns(): number {
  const [count, setCount] = useState(0);
  useEffect(() => {
    const back = () => setCount((before) => before + 1);
    window.addEventListener('focus', back);
    return () => window.removeEventListener('focus', back);
  }, []);
  return count;
}

const ALLOWED: Record<Allowed, Condition> = {
  yes: { words: 'Allowed', kind: 'ready' },
  no: { words: 'Not allowed', kind: '' },
  'not asked': { words: 'Not allowed', kind: '' },
  'not running': { words: 'Chrome isn’t running', kind: '' },
};

/** What needs the user's permission is asked for only here, by a click. */
export function Permissions() {
  const { store, shell } = useHere();
  const { status } = useStore();
  const [asked, setAsked] = useState(0);
  const now = useAnswer<Status>({ do: 'status' }, `${useReturns()} ${asked}`) ?? status!;
  const allow = async (what: 'site' | 'control') => {
    try {
      // the computer asks only once. After that it's in its settings
      if ((await shell.ask<Allowed>({ do: 'allow', what })) === 'no') await shell.privacy(what);
    } catch (why) {
      store.tell(why instanceof Error ? why.message : String(why));
    }
    setAsked((before) => before + 1);
  };
  const row = (what: 'site' | 'control', title: string, words: string, list: string) => {
    const is = now.allowed[what];
    return (
      <li>
        <b>{title}</b>
        <span className="note">
          {words}
          {is === 'no' && <p>System Settings &gt; Privacy &amp; Security &gt; {list}: turn on Arc Host.</p>}
        </span>
        <span className="inline">
          <State {...ALLOWED[is]} />
          {is !== 'yes' && <Button isSmall disabled={is === 'not running'} onClick={() => void allow(what)}>Allow…</Button>}
        </span>
      </li>
    );
  };
  return (
    <Block title="Permissions">
      <ul className="lines">
        {row('site', 'Chrome', 'Layers for sites, Google Meet', 'Automation')}
        <li><b>Google Meet</b><span className="note">In Chrome: View &gt; Developer &gt; Allow JavaScript from Apple Events</span><span /></li>
        {row('control', 'Accessibility', 'Mute and camera keys in Zoom, Teams, Slack', 'Accessibility')}
      </ul>
    </Block>
  );
}

/** The background service: how it is, and starting and stopping it. */
export function Service() {
  const { store, shell } = useHere();
  const { service } = useStore();
  const [login, setLogin] = useState<Login | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const returns = useReturns();
  const look = useCallback(() => shell.login().then(setLogin, () => {}), [shell]);
  useEffect(() => void look(), [look, service, returns]);
  const run = (words: string | null, what: () => Promise<void>) => {
    setBusy(words);
    void what().catch((why) => store.tell(String(why))).then(look).then(() => setBusy(null));
  };

  const runs = service === 'here';
  const isKnown = login !== null && login !== 'not found';
  // one that macOS didn't start, as while Arc Host is worked on, can't be stopped from here
  const isSet = login === 'on' || login === 'not at login';
  const words = busy ?? (runs ? 'Running'
    : login === null || service === 'unknown' ? 'Looking…'
      : login === 'not found' ? 'Not installed'
        : login === 'needs user' ? 'Disabled in the computer’s settings' : 'Stopped');
  return (
    <Block title="Service" words={<State words={words} kind={runs && !busy ? 'ready' : ''} />}>
      <div className="inline">
        <Button disabled={!!busy || !isKnown || runs} onClick={() => run('Starting…', shell.start)}>Start</Button>
        <Button disabled={!!busy || !isSet || !runs} onClick={() => run('Stopping…', shell.stop)}>Stop</Button>
        <Button disabled={!!busy || !isSet || !runs} onClick={() => run('Restarting…', shell.restart)}>Restart</Button>
        <Check title="Start at login" isOn={login === 'on'} disabled={!!busy || !isSet} onSet={(isOn) => run(null, () => shell.atLogin(isOn))} />
      </div>
    </Block>
  );
}

/** Which version this is, and getting another one. */
function Updates() {
  const { store, shell } = useHere();
  const { status, service, update: { newer, look } } = useStore();
  const [build, setBuild] = useState<string | null>(null);
  const [busy, setBusy] = useState<'release' | 'file' | null>(null);
  const [trouble, setTrouble] = useState<string | null>(null);
  useEffect(() => void shell.build().then(setBuild, () => {}), [shell]);
  const failed = (why: unknown) => {
    setBusy(null);
    setTrouble(alone(String(why)));
  };
  const begin = (what: 'release' | 'file') => {
    setBusy(what);
    setTrouble(null);
  };
  // once either is done, the app ends
  const get = () => {
    begin('release');
    shell.getUpdate().catch(failed);
  };
  const pick = () => {
    begin('file');
    shell.update().then((isPicked) => isPicked || setBusy(null), failed);
  };
  const isNewest = look === 'done' && !newer;
  const words = look === 'looking' ? 'Checking…' : [status?.version, isNewest && 'up to date'].filter(Boolean).join(', ');
  return (
    <Block title="Updates" words={<span role="status" title={build ? `Built ${build}` : undefined}>{words}</span>}>
      {newer && (
        <section className="install" aria-label="Update">
          <b>Arc Host {newer.version} is available</b>
          <Notes text={newer.notes} />
          <div className="inline">
            <Button look="main-one" disabled={!!busy} onClick={get}>{busy === 'release' ? 'Updating…' : 'Update'}</Button>
            <span className="note">Arc Host restarts. Unsaved changes are kept.</span>
          </div>
        </section>
      )}
      {typeof look === 'object' && <p className="bad" role="status">{alone(look.why)}</p>}
      {trouble && <p className="bad" role="status">{trouble}</p>}
      <div className="inline">
        <Button disabled={look === 'looking' || !!busy} onClick={() => void store.lookForUpdate()}>Check now</Button>
        {service === 'here' && (
          <Check title="Check daily" isOn={store.settings().looksForUpdates !== false} onSet={(looksForUpdates) => store.set({ looksForUpdates })} />
        )}
        <span className="grow" />
        <Button disabled={!!busy} onClick={pick}>{busy === 'file' ? 'Installing…' : 'Install from file…'}</Button>
      </div>
    </Block>
  );
}

/** What's new, as the release has it: a list, and lines between. */
function Notes({ text }: { text: string }) {
  const lines = text.split('\n').map((line) => line.trim()).filter(Boolean);
  return <div className="notes">{lines.map((line, i) => <p key={i}>{line.replace(/^#+ /, '').replace(/^[-*] /, '• ')}</p>)}</div>;
}

/** Nothing's read back from the backups, unless the user loads one on the keyboard's page. */
function Folders() {
  const { store, shell } = useHere();
  const { board } = useStore();
  const { settings, copies } = useStore().status!;
  const tell = (why: unknown) => store.tell(String(why));
  const load = async () => {
    const folder = await shell.folder('Choose a folder with a backup').catch(tell);
    if (!folder) return;
    const why = await store.tryEdit({ do: 'restore', folder });
    if (why) store.tell(why);
    else if (store.get().page?.edits.length === 0) store.tell('The keyboard has all of it already.', false);
  };
  const row = (name: 'folder' | 'firmware', title: string, asks: string, trouble?: string | null) => {
    const path = settings[name];
    const choose = () => shell.folder(asks).then((picked) => picked && store.change({ [name]: picked }), tell);
    return (
      <li>
        <b>{title}</b>
        <span className={path ? 'path' : 'note'}>{path ?? 'Not set'}{path && trouble && <p className="bad">{alone(trouble)}</p>}</span>
        <span className="inline">
          <Button isSmall onClick={choose}>Choose…</Button>
          <Button isSmall disabled={!path} onClick={() => void shell.reveal(path!).catch(tell)}>Open</Button>
          <Button isSmall disabled={!path} onClick={() => store.change({ [name]: null })}>Remove</Button>
        </span>
      </li>
    );
  };
  return (
    <Block title="Folders">
      <ul className="lines">
        {row('folder', 'Backups', 'Choose a folder for backups', copies.trouble)}
        {row('firmware', 'Firmware', 'Choose the folder with the keyboard’s firmware')}
      </ul>
      <div className="inline"><Button disabled={!board || !store.isThere()} onClick={() => void load()}>Load from folder…</Button></div>
    </Block>
  );
}

const SIZES = [50, 100, 250];
const SETTING = { logs: 'logSpace', metrics: 'metricsSpace' } as const;

/** How much there is of something, and how much there may be. */
function Space({ what, title }: { what: 'logs' | 'metrics'; title: string }) {
  const { store, shell } = useHere();
  const { settings } = useStore().status!;
  const most = settings[SETTING[what]];
  const [times, setTimes] = useState(0);
  const [isSure, setSure] = useState(false);
  const used = useAnswer<Record<'logs' | 'metrics', number>>({ do: 'space' }, `${useReturns()} ${times} ${most}`)?.[what];
  const clear = () => {
    setSure(false);
    shell.ask({ do: 'clearLogs' }).catch((why: Error) => store.tell(why.message)).then(() => setTimes((before) => before + 1));
  };
  // what's set may be another
  const sizes = [...new Set([...SIZES, most])].sort((a, b) => a - b).map((value) => ({ value, title: `${value} MB` }));
  return (
    <Block title={title} words={used === undefined ? null : sizeOf(used)}>
      <progress value={(used ?? 0) / 1_000_000} max={most} aria-label={title} />
      <div className="inline">
        <span>Max size</span>
        <Segments label={`Max size, ${title}`} options={sizes} on={most} onPick={(value) => store.change({ [SETTING[what]]: value })} />
        <span className="grow" />
        {what === 'logs' && (isSure
          ? <><Button look="danger" onClick={clear}>Delete</Button><Button onClick={() => setSure(false)}>Cancel</Button></>
          : <Button disabled={!used} onClick={() => setSure(true)}>Delete logs…</Button>)}
      </div>
    </Block>
  );
}
