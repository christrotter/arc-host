// What's set for this computer. What's set for the keyboard is on its own page.

import { useCallback, useEffect, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Chips, Segments } from '../controls.tsx';
import { sizeOf } from '../logs/read.ts';
import type { Log, Login } from '../shell.ts';
import { pickedOf } from '../theme/wear.ts';
import type { Allowed, AppSettings, Debug, Status } from '../types.ts';
import { alone } from '../words.ts';
import type { Condition } from './conditions.ts';
import { Block, Page, State } from './Page.tsx';
import { Palettes } from './Palettes.tsx';

export function SettingsPage() {
  const { service } = useStore();
  const isHere = service === 'here';
  return (
    <Page title="Settings" isWhole>
      <Service />
      <Version />
      {isHere && <Looks />}
      {isHere && <Allowances />}
      {isHere && <Copies />}
      {isHere && <Builds />}
      {isHere && <LogRules />}
    </Page>
  );
}

const APPEARANCES: { value: NonNullable<AppSettings['appearance']>; title: string }[] = [
  { value: 'auto', title: 'As the computer' },
  { value: 'light', title: 'Light' },
  { value: 'dark', title: 'Dark' },
];

function Looks() {
  const { store, shell } = useHere();
  const { status, themes: all } = useStore();
  const { appearance = 'auto' } = status?.settings.app ?? {};
  const { themes, problems } = all ?? { themes: [], problems: [] };
  const on = all && pickedOf(all, status?.settings.app);
  return (
    <Block title="Look">
      <ul className="rows">
        <li>
          <span className="what">Theme</span>
          <Chips label="Theme" options={themes.map(({ id, name }) => ({ value: id, title: name }))} on={on?.theme.id ?? null} onPick={(value) => store.set({ theme: value })} />
        </li>
        <li>
          <span className="what">Light or dark</span>
          <Segments label="Light or dark" options={APPEARANCES} on={appearance} onPick={(value) => store.set({ appearance: value })} />
        </li>
        {all && on && <Palettes all={all} {...on} />}
        <li>
          <span className="what">Your own themes</span>
          <span className="note">Each folder in there is one, and what’s changed in it shows at once</span>
          <Button isSmall onClick={() => shell.showThemes().catch((why) => store.tell(String(why)))}>Show the folder</Button>
          {problems.map(({ id, words, isFatal }, i) => <p key={i} className={isFatal ? 'bad' : 'note'} data-theme-problem>{id}: {words}</p>)}
        </li>
      </ul>
    </Block>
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
  'not asked': { words: 'Not asked yet', kind: '' },
  'not running': { words: 'Open Chrome to see', kind: '' },
};

/** What needs the user's permission is asked for only here, by a click. */
export function Allowances() {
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
  const row = (what: 'site' | 'control', title: string, list: string) => {
    const is = now.allowed[what];
    return (
      <li>
        <span className="what">{title}</span>
        <State {...ALLOWED[is]} />
        {is !== 'yes' && <Button isSmall disabled={is === 'not running'} onClick={() => void allow(what)}>Allow…</Button>}
        {is === 'no' && <p className="note">In macOS’s settings, under Privacy & Security and then {list}, turn on Arc Host.</p>}
      </li>
    );
  };
  const hasKeys = status!.settings.meetingKeys;
  return (
    <>
      <Block title="Sites" words="So a layer can be on while a site is in front, and not only an app">
        <ul className="rows">{row('site', 'Chrome', 'Automation')}</ul>
      </Block>
      <Block
        title="Meeting keys" words="The keys that turn the microphone and the camera on and off in a call"
        more={(
          <Segments
            label="Meeting keys" options={ON_OFF} on={hasKeys}
            onPick={(meetingKeys) => store.change({ meetingKeys })}
          />
        )}
      >
        {hasKeys && (
          <ul className="rows">
            {row('control', 'Zoom, Teams and Slack', 'Accessibility')}
            <li>
              <span className="what">Google Meet</span>
              <span className="note">needs Chrome above, and in Chrome’s menu View, Developer, Allow JavaScript from Apple Events</span>
            </li>
          </ul>
        )}
      </Block>
    </>
  );
}

/** Nothing's read back from there, unless the user brings one back on the keyboard's page. */
function Copies() {
  const { store, shell } = useHere();
  const { settings, copies } = useStore().status!;
  const { folder } = settings;
  const tell = (why: unknown) => store.tell(String(why));
  const choose = () => shell.folder('Pick a folder for copies of your keyboards’ setups').then((picked) => picked && store.change({ folder: picked }), tell);
  return (
    <Block
      title="Copies in a folder" words="Each keyboard’s setup is written there after every change, for a history of your own"
      more={<Button isSmall onClick={choose}>{folder ? 'Pick another…' : 'Pick one…'}</Button>}
    >
      {folder && (
        <ul className="rows">
          <li>
            <span className="path">{folder}</span>
            <Button isSmall onClick={() => void shell.reveal(folder).catch(tell)}>Show it</Button>
            <Button isSmall onClick={() => store.change({ folder: null })}>Stop</Button>
          </li>
        </ul>
      )}
      {folder && copies.trouble && <p className="bad">{alone(copies.trouble)}</p>}
    </Block>
  );
}

/** Only for a computer where the firmware is built. */
function Builds() {
  const { store, shell } = useHere();
  const { firmware } = useStore().status!.settings;
  const tell = (why: unknown) => store.tell(String(why));
  const choose = () => shell.folder('Pick the folder with the keyboard’s firmware').then((picked) => picked && store.change({ firmware: picked }), tell);
  return (
    <Block
      title="Firmware folder" words="If you build the firmware on this computer. The Devices page can build and install it then"
      more={<Button isSmall onClick={choose}>{firmware ? 'Pick another…' : 'Pick it…'}</Button>}
    >
      {firmware && (
        <ul className="rows">
          <li>
            <span className="path">{firmware}</span>
            <Button isSmall onClick={() => void shell.reveal(firmware).catch(tell)}>Show it</Button>
            <Button isSmall onClick={() => store.change({ firmware: null })}>Stop</Button>
          </li>
        </ul>
      )}
    </Block>
  );
}

const FILES = [2, 5, 10, 20, 50];
const MEGABYTES = [1, 2, 5, 8];

/** The usual ones, and what's set if it's another. */
const numbers = (usual: number[], now: number, unit = '') =>
  [...new Set([...usual, now])].sort((a, b) => a - b).map((value) => ({ value, title: `${value}${unit}` }));

const DEBUGS: { value: Debug; title: string }[] = [
  { value: 'off', title: 'Off' },
  { value: 'service', title: 'Service' },
  { value: 'keyboard', title: 'Keyboard' },
  { value: 'all', title: 'All' },
];

/** How much is kept of each log, and how much goes in. */
function LogRules() {
  const { store, shell } = useHere();
  const { logFiles, logMegabytes, debug } = useStore().status!.settings;
  const [logs, setLogs] = useState<Log[] | null>(null);
  const [isSure, setSure] = useState(false);
  const returns = useReturns();
  const look = useCallback(() => shell.logs().then(setLogs, () => {}), [shell]);
  useEffect(() => void look(), [look, returns, logFiles]);
  const clear = () => {
    setSure(false);
    shell.ask({ do: 'clearLogs' }).catch((why: Error) => store.tell(why.message)).then(look);
  };
  const size = sizeOf(logs?.reduce((sum, log) => sum + log.size, 0) ?? 0);
  const files = logs?.length === 1 ? '1 file' : `${logs?.length} files`;
  return (
    <Block title="Logs" words="What happened, each build, and each second of the keyboard. When a file is full a new one starts, and the oldest goes">
      <ul className="rows">
        <li>
          <span className="what">Files of each</span>
          <Segments label="Files of each" options={numbers(FILES, logFiles)} on={logFiles} onPick={(value) => store.change({ logFiles: value })} />
          <span className="note">With fewer, the oldest are deleted right away</span>
        </li>
        <li>
          <span className="what">A file is full at</span>
          <Segments
            label="A file is full at" options={numbers(MEGABYTES, logMegabytes, ' MB')} on={logMegabytes}
            onPick={(value) => store.change({ logMegabytes: value })}
          />
        </li>
        <li>
          <span className="what">Extra debug lines</span>
          <Segments label="Extra debug lines" options={DEBUGS} on={debug} onPick={(value) => store.change({ debug: value })} />
          <span className="note">What the app asks for, what the keyboard says</span>
        </li>
        {logs && logs.length > 0 && (
          <li>
            <span className="what">On this computer</span>
            <span>{size} in {files}</span>
            {isSure ? (
              <>
                <Button isSmall look="danger" onClick={clear}>Delete them</Button>
                <Button isSmall onClick={() => setSure(false)}>Keep them</Button>
              </>
            ) : <Button isSmall onClick={() => setSure(true)}>Clear logs…</Button>}
          </li>
        )}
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
  const run = (words: string, what: () => Promise<void>) => {
    setBusy(words);
    void what().catch((why) => store.tell(String(why))).then(look).then(() => setBusy(null));
  };
  const start = () => run('Starting…', shell.start);

  const runs = service === 'here';
  const isKnown = login !== null && login !== 'not found';
  // one that macOS didn't start, as while Arc Host is worked on, can't be stopped from here
  const isOurs = runs && login === 'on';
  const words = busy ?? (runs ? 'Running'
    : login === null || service === 'unknown' ? 'Looking…'
      : login === 'not found' ? 'Not installed'
        : login === 'needs user' ? 'Disabled in the computer’s settings' : 'Stopped');
  return (
    <Block title="Service" words="Runs in the background, also while this window is closed: layers for apps, saving, WLED, the meeting keys">
      <ul className="rows">
        <li>
          <span className="what">Status</span>
          <State words={words} kind={runs && !busy ? 'ready' : ''} />
          <Button isSmall disabled={!!busy || !isKnown || runs} onClick={start}>Start</Button>
          <Button isSmall disabled={!!busy || !isOurs} onClick={() => run('Stopping…', shell.stop)}>Stop</Button>
          <Button isSmall disabled={!!busy || !isOurs} onClick={() => run('Restarting…', shell.restart)}>Restart</Button>
        </li>
        {isKnown && (
          <li>
            <span className="what">Start at login</span>
            <Segments
              label="Start at login" options={ON_OFF} on={login === 'on'}
              onPick={(isOn) => {
                if (busy || isOn === (login === 'on')) return;
                if (isOn) start();
                else run('Stopping…', shell.disable);
              }}
            />
            <span className="note">Off also stops it now, and On starts it</span>
          </li>
        )}
      </ul>
    </Block>
  );
}

const ON_OFF = [{ value: true, title: 'On' }, { value: false, title: 'Off' }];

/** Which version this is, and getting a newer one. */
function Version() {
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
  const words = look === 'looking' ? 'Looking…' : typeof look === 'object' ? alone(look.why) : look === 'done' ? 'This is the newest version' : '';
  return (
    <Block
      title="This app" words={[status && `Version ${status.version}`, build && `built ${build}`].filter(Boolean).join(', ')}
      more={<Button isSmall disabled={look === 'looking' || !!busy} onClick={() => void store.lookForUpdate()}>Check for updates</Button>}
    >
      {newer ? (
        <section className="install" aria-label="Update">
          <b>Arc Host {newer.version} is available</b>
          <Notes text={newer.notes} />
          <p className="note">Arc Host closes and opens again by itself. What you haven’t saved is kept.</p>
          <div className="line-up">
            <Button isSmall look="main-one" disabled={!!busy} onClick={get}>{busy === 'release' ? 'Updating…' : 'Update'}</Button>
          </div>
        </section>
      ) : words && <p className={typeof look === 'object' ? 'bad' : 'note'} role="status">{words}</p>}
      {trouble && <p className="bad" role="status">{trouble}</p>}
      <ul className="rows">
        {service === 'here' && (
          <li>
            <span className="what">Look for updates</span>
            <Segments
              label="Look for updates" options={ON_OFF} on={store.settings().looksForUpdates !== false}
              onPick={(looksForUpdates) => store.set({ looksForUpdates })}
            />
            <span className="note">Once a day, on GitHub. Nothing is installed by itself</span>
          </li>
        )}
        <li>
          <span className="what">Another version</span>
          <span className="note">An older one, or one that isn’t on GitHub</span>
          <Button isSmall disabled={!!busy} onClick={pick}>{busy === 'file' ? 'Updating…' : 'Update from a file…'}</Button>
        </li>
      </ul>
    </Block>
  );
}

/** What's new, as the release has it: a list, and lines between. */
function Notes({ text }: { text: string }) {
  const lines = text.split('\n').map((line) => line.trim()).filter(Boolean);
  return <div className="notes">{lines.map((line, i) => <p key={i}>{line.replace(/^#+ /, '').replace(/^[-*] /, '• ')}</p>)}</div>;
}
