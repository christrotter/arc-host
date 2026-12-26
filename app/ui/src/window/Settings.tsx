// What's set for this computer. What's set for the keyboard is on its own page.

import { useCallback, useEffect, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Chips, Segments } from '../controls.tsx';
import type { Login } from '../shell.ts';
import { THEMES } from '../theme.ts';
import type { Allowed, AppSettings, Status } from '../types.ts';
import { alone } from '../words.ts';
import type { Condition } from './conditions.ts';
import { Block, Page, State } from './Page.tsx';

export function SettingsPage() {
  const { service } = useStore();
  const isHere = service === 'here';
  return (
    <Page title="Settings" isWhole>
      {isHere && <Looks />}
      {isHere && <Allowances />}
      {isHere && <Copies />}
      {isHere && <Builds />}
      <Service />
      <Version />
    </Page>
  );
}

const APPEARANCES: { value: NonNullable<AppSettings['appearance']>; title: string }[] = [
  { value: 'auto', title: 'As the computer' },
  { value: 'light', title: 'Light' },
  { value: 'dark', title: 'Dark' },
];

function Looks() {
  const { store } = useHere();
  const { theme, appearance = 'auto' } = useStore().status?.settings.app ?? {};
  const on = THEMES.find(({ id }) => id === theme) ?? THEMES[0]!;
  return (
    <Block title="Look">
      <ul className="rows">
        <li>
          <span className="what">Theme</span>
          <Chips label="Theme" options={THEMES.map(({ id, name }) => ({ value: id, title: name }))} on={on.id} onPick={(value) => store.set({ theme: value })} />
        </li>
        <li>
          <span className="what">Light or dark</span>
          <Segments label="Light or dark" options={APPEARANCES} on={appearance} onPick={(value) => store.set({ appearance: value })} />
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
function Allowances() {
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
            label="Meeting keys" options={[{ value: true, title: 'On' }, { value: false, title: 'Off' }]} on={hasKeys}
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

function Service() {
  const { store, shell } = useHere();
  const { service } = useStore();
  const [login, setLogin] = useState<Login | null>(null);
  const returns = useReturns();
  const look = useCallback(() => shell.login().then(setLogin, () => {}), [shell]);
  useEffect(() => void look(), [look, service, returns]);
  const turn = (what: Promise<void>) => what.catch((why) => store.tell(String(why))).then(look);

  const runs = service === 'here';
  const words = login === 'needs user' ? 'It’s turned off in the computer’s settings'
    : login === 'on' ? (runs ? 'It runs, and starts when you log in' : 'It isn’t running')
      : runs ? 'It runs, but doesn’t start when you log in' : 'It’s off';
  return (
    <Block title="In the background" words="Does the work, also while this window is closed: layers for apps, saving, WLED, the meeting keys">
      <ul className="rows">
        <li>
          <State words={login === null ? 'Looking…' : words} kind={runs ? 'ready' : ''} />
          {login === 'on' && runs && <Button isSmall onClick={() => void turn(shell.stop())}>Turn it off</Button>}
          {login !== null && login !== 'not found' && !(login === 'on' && runs) && (
            <Button isSmall onClick={() => void turn(shell.start())}>{login === 'on' ? 'Start it' : 'Turn it on'}</Button>
          )}
        </li>
      </ul>
    </Block>
  );
}

function Version() {
  const { store, shell } = useHere();
  const [build, setBuild] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  useEffect(() => void shell.build().then(setBuild, () => {}), [shell]);
  const update = () => {
    setIsBusy(true);
    // once it's done, the app ends
    shell.update().then((isDone) => isDone || setIsBusy(false), (why) => {
      setIsBusy(false);
      store.tell(alone(String(why)));
    });
  };
  return (
    <Block
      title="This app" words="An update is a file from the computer where the app was built. Arc Host opens again by itself, with your unsaved changes"
      more={<Button isSmall disabled={isBusy} onClick={update}>{isBusy ? 'Updating…' : 'Update from a file…'}</Button>}
    >
      <ul className="rows">
        <li><span className="note">{build ? `Built ${build}` : 'Not an installed one'}</span></li>
      </ul>
    </Block>
  );
}
