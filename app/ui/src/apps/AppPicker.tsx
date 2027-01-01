// Picks an app or a site: by a click on its window, from all that are installed, or by typing. Those that were
// in front lately come first, then those that run.

import { useEffect, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Text, names } from '../controls.tsx';
import type { App, Front, Match } from '../types.ts';
import { Picture } from './Picture.tsx';
import { remember } from './useApps.ts';

export interface Picked {
  match: Match;
  /** what a layer for it could be called */
  name: string;
}

interface Props {
  onPick(picked: Picked): void;
  onCancel(): void;
}

/** A site as the core has them: only its host. */
export function siteOf(typed: string): string | null {
  const host = typed.trim().toLowerCase().replace(/^[a-z]+:\/\//, '').split(/[/?#]/)[0]!.split('@').at(-1)!.replace(/:\d+$/, '');
  return /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(host) || host === 'localhost' ? host : null;
}

export function AppPicker({ onPick, onCancel }: Props) {
  const { store, shell } = useHere();
  const { status } = useStore();
  const [running, setRunning] = useState<App[]>([]);
  const [installed, setInstalled] = useState<App[]>([]);
  const [recent, setRecent] = useState<Front[]>([]);
  const [typed, setTyped] = useState('');
  /** the browser, which also has sites to pick from */
  const [browser, setBrowser] = useState<App | null>(null);
  const [isPointing, setPointing] = useState(false);

  useEffect(() => {
    const show = (set: (all: App[]) => void) => (all: App[]) => {
      all.forEach(remember);
      set(all);
    };
    shell.apps().then(show(setRunning), () => {});
    shell.installed().then(show(setInstalled), () => {});
    shell.ask<{ recent: Front[] }>({ do: 'recent' }).then((answer) => setRecent(answer.recent), () => {});
  }, [shell]);

  const pick = (app: App) => {
    if (app.bundleId === status?.browser) {
      setBrowser(app);
      setTyped('');
    } else {
      onPick({ match: { bundleId: app.bundleId }, name: app.name });
    }
  };
  const point = async () => {
    setPointing(true);
    try {
      const app = await shell.point();
      if (app) {
        remember(app);
        pick(app);
      }
    } catch (why) {
      store.tell(String(why));
    }
    setPointing(false);
  };

  const wanted = typed.trim().toLowerCase();
  const site = siteOf(typed);
  const sites = [...new Set(recent.flatMap((one) => one.site ?? []))].filter((one) => one.includes(wanted));
  const pickSite = (one: string) => onPick({ match: { domain: one }, name: one });
  const isRunning = new Set(running.map(({ bundleId }) => bundleId));
  const rank = (app: App) => {
    const at = recent.findIndex((one) => one.bundleId === app.bundleId);
    return !isRunning.has(app.bundleId) ? recent.length + 1 : at < 0 ? recent.length : at;
  };
  const listed = [...running, ...installed.filter(({ bundleId }) => !isRunning.has(bundleId))]
    .filter((app) => app.name.toLowerCase().includes(wanted))
    .sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name));

  return (
    <div className="picker">
      <div className="line-up">
        <Text
          value={typed} autoFocus onType={setTyped} aria-label="Search"
          placeholder={browser ? 'Search, or type a site' : 'Search apps or type a site'}
          onKeyDown={(event) => {
            if (event.key === 'Escape') onCancel();
            else if (event.key === 'Enter' && site) pickSite(site);
            else if (event.key === 'Enter' && !browser && wanted && listed[0]) pick(listed[0]);
            else return;
            event.preventDefault();
          }}
        />
        {!browser && <Button isOn={isPointing} title="Click the app’s window. Esc to cancel." onClick={point}>Select the app</Button>}
      </div>
      <div className="choices">
        {browser && (
          <button type="button" className="choice" onClick={() => onPick({ match: { bundleId: browser.bundleId }, name: browser.name })}>
            <Picture match={{ bundleId: browser.bundleId }} />
            <span className="words">All sites in {browser.name}</span>
          </button>
        )}
        {site && !sites.includes(site) && <SiteChoice site={site} onPick={pickSite} />}
        {!browser && listed.map((app) => (
          <button key={app.bundleId} type="button" className="choice" onClick={() => pick(app)}>
            <Picture match={{ bundleId: app.bundleId }} />
            <span className="words">{app.name}</span>
          </button>
        ))}
        {sites.length > 0 && (browser || wanted) && (
          <>
            <h4>Recent sites</h4>
            {sites.map((one) => <SiteChoice key={one} site={one} onPick={pickSite} />)}
          </>
        )}
        {listed.length === 0 && sites.length === 0 && !site && <p className="none">No match.</p>}
      </div>
      <div className={names({ 'line-up': true })}>
        <Button isSmall onClick={onCancel}>Cancel</Button>
      </div>
    </div>
  );
}

const SiteChoice = ({ site, onPick }: { site: string; onPick(site: string): void }) => (
  <button type="button" className="choice" onClick={() => onPick(site)}>
    <Picture match={{ domain: site }} />
    <span className="words">{site}</span>
  </button>
);
