// Firmware for a board: installing it, and building it on a computer that has its folder. The service does both, and says
// what the user has to know and do.

import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Segments, Text, names } from '../controls.tsx';
import { boardsOf } from '../store.ts';
import type { Board, Build, Remark } from '../types.ts';
import { alone } from '../words.ts';
import { Block } from './Page.tsx';

type Product = Board['product'];

const THE = { keyboard: 'the keyboard', pedals: 'the pedals' };
/** A list of builds can be long, and it's the last ones that matter. */
const FEW = 4;

export const messageOf = (why: unknown) => (why instanceof Error ? why.message : String(why));

/**
 * The install that runs, or how the last one ended. It's on the page of its board. A board that's in its bootloader isn't
 * in the list, so then it's on whichever page is on show.
 */
export function Installing({ board }: { board: Board | null }) {
  const { store, shell } = useHere();
  const state = useStore();
  const [isAsking, setIsAsking] = useState(false);
  const { now, ended } = state.status?.install ?? { now: null, ended: null };
  const run = now ?? ended;
  const box = useRef<HTMLElement>(null);
  // the button that begins it is far below, and so may be what the user reads when it has something for them to do
  useEffect(() => box.current?.scrollIntoView({ block: 'nearest' }), [now?.board, now?.isByHand, ended?.words]);
  if (state.service !== 'here' || !run) return null;
  if (run.board !== board?.id && boardsOf(state).some(({ id }) => id === run.board)) return null;
  const stop = () => shell.ask({ do: 'stopInstall' }).catch((why) => store.tell(messageOf(why)));
  if (now) {
    return (
      <section ref={box} className={names({ install: true, 'by-hand': now.isByHand })} aria-label="Install">
        <b>{now.isByHand ? 'Your turn' : `Installing on ${THE[now.product]}`}</b>
        <p role="status">{now.words}</p>
        {now.isLong ? <progress value={state.written} aria-label="Written" /> : !now.isByHand && <progress aria-label="Installing" />}
        {now.canCancel && <div className="line-up"><Button isSmall onClick={stop}>Stop</Button></div>}
      </section>
    );
  }
  const { firmware, product, words, isDone, isBad } = ended!;
  return (
    <section ref={box} className="install" aria-label="Install">
      <b>{isDone ? 'Installed' : `Not all installed on ${THE[product]}`}</b>
      <p className={names({ bad: isBad })} role="status">{words}</p>
      {isAsking ? <Ask board={run.board} product={product} firmware={firmware} onClose={() => setIsAsking(false)} /> : (
        <div className="line-up">
          {!isDone && <Button isSmall look="main-one" onClick={() => setIsAsking(true)}>Try again…</Button>}
          <Button isSmall onClick={stop}>Dismiss</Button>
        </div>
      )}
    </section>
  );
}

interface AskProps {
  board: string;
  product: Product;
  firmware: string;
  onClose(): void;
}

/** What the user should know before it's installed, and the button that begins it. */
function Ask({ board, product, firmware, onClose }: AskProps) {
  const { shell } = useHere();
  const [remarks, setRemarks] = useState<Remark[] | null>(null);
  const [trouble, setTrouble] = useState<string | null>(null);
  const [isBegun, setIsBegun] = useState(false);
  useEffect(() => {
    let isOver = false;
    shell.ask<Remark[]>({ do: 'lookOver', board, firmware }).then(
      (all) => void (isOver || setRemarks(all)),
      (why) => void (isOver || setTrouble(messageOf(why))),
    );
    return () => {
      isOver = true;
    };
  }, [shell, board, firmware]);
  const install = async () => {
    setIsBegun(true);
    try {
      await shell.ask({ do: 'install', board, firmware, accepted: remarks!.map(({ words }) => words) });
      onClose();
    } catch (why) {
      setTrouble(messageOf(why));
      setIsBegun(false);
    }
  };
  const canGo = !!remarks && !remarks.some(({ stops }) => stops);
  return (
    <div className="asked">
      {!remarks && !trouble && <p className="note" role="status">Checking it…</p>}
      {!!remarks?.length && (
        <ul>{remarks.map(({ words, stops }) => <li key={words} className={names({ bad: stops })}>{words}</li>)}</ul>
      )}
      {canGo && (
        <p className="note">
          {alone(THE[product])} can’t be used while this runs, which takes a few minutes. {product === 'keyboard' && 'Its layers and settings are kept. '}
          Leave the cable in, unless this page says otherwise.
        </p>
      )}
      {trouble && <p className="bad" role="status">{alone(trouble)}</p>}
      <div className="line-up">
        {canGo && <Button isSmall look="main-one" disabled={isBegun} onClick={() => void install()}>Install it</Button>}
        <Button isSmall onClick={onClose}>{canGo ? 'Not now' : 'Close'}</Button>
      </div>
    </div>
  );
}

/** What there is to install on a board. */
export function Firmware({ board }: { board: Board }) {
  const { store, shell } = useHere();
  const { told, status } = useStore();
  const { install, building, settings } = status!;
  const [changes, setChanges] = useState(0);
  const [asking, setAsking] = useState<string | null>(null);
  const [isWhole, setIsWhole] = useState(false);
  /** where the last file was written */
  const [saved, setSaved] = useState<string | null>(null);
  const when = `${told} ${changes} ${building.isRunning} ${settings.firmware}`;
  const all = useAnswer<Build[]>({ do: 'firmware', board: board.id }, when);
  // one with something wrong says what's in the way
  const isBusy = board.stage !== 'ready' && board.stage !== 'trouble';
  const tell = (why: unknown) => store.tell(messageOf(why));
  const open = async () => {
    const opened = await shell.openFirmware().catch(tell);
    if (!opened) return;
    setChanges(changes + 1);
    setAsking(opened.id);
  };
  const forget = (id: string) => shell.ask({ do: 'forgetFirmware', firmware: id }).catch(tell).then(() => setChanges(changes + 1));
  const save = (id: string) => shell.saveFirmware(id).then((path) => path && setSaved(path), tell);
  // one that isn't for this board isn't in its list
  const isMissing = asking !== null && !!all && !all.some(({ id }) => id === asking);
  const shown = all?.filter((one, i) => isWhole || i < FEW || one.id === asking || one.isOn);
  return (
    <Block
      title="Firmware" words="What can be installed on it"
      more={<Button isSmall onClick={() => void open()}>Open a file…</Button>}
    >
      <ul className="rows">
        {shown?.map(({ id, title, words, isOn, isOpened }) => (
          <li key={id}>
            <span className="what">{title}</span>
            <span className="note">{[words, isOn].filter(Boolean).join('. ')}</span>
            {isOpened && <Button isSmall onClick={() => void forget(id)}>Remove</Button>}
            {!isOpened && board.product === 'keyboard' && (
              <Button isSmall title="With the pedals’ newest one, for another computer" onClick={() => void save(id)}>Save as a file…</Button>
            )}
            <Button isSmall disabled={!!install.now || asking === id || isBusy} onClick={() => setAsking(id)}>Install…</Button>
            {asking === id && !install.now && <Ask board={board.id!} product={board.product} firmware={id} onClose={() => setAsking(null)} />}
          </li>
        ))}
        {all?.length === 0 && <li className="note">None yet. A firmware file ends in .arcfirmware.</li>}
      </ul>
      {!!shown && shown.length < all!.length && (
        <Button isSmall look="plain" onClick={() => setIsWhole(true)}>Show all {all!.length}</Button>
      )}
      {isMissing && <p className="note" role="status">That file has nothing for {THE[board.product]}.</p>}
      {saved && (
        <p className="note" role="status">
          It’s in <span className="path">{saved}</span>. <Button isSmall look="plain" onClick={() => void shell.reveal(saved).catch(tell)}>Show it</Button>
        </p>
      )}
    </Block>
  );
}

/** Builds the firmware with the script that comes with it. */
export function Builder({ product }: { product: Product }) {
  const { store, shell } = useHere();
  const { building } = useStore().status!;
  const isOurs = building.product === product;
  const isRunning = isOurs && building.isRunning;
  const output = useRef<HTMLPreElement>(null);
  const last = building.lines.at(-1);
  useLayoutEffect(() => {
    if (output.current) output.current.scrollTop = output.current.scrollHeight;
  }, [last, building.lines.length]);
  const ask = (request: { do: string } & Record<string, unknown>) => void shell.ask(request).catch((why) => store.tell(messageOf(why)));
  return (
    <Block
      title="Build" words={`Makes new firmware for ${THE[product]}, from the firmware folder. Nothing is installed`}
      more={isRunning ? <Button isSmall onClick={() => ask({ do: 'stopBuild' })}>Stop</Button> : (
        <Button isSmall disabled={building.isRunning} onClick={() => ask({ do: 'build', pedals: product === 'pedals' })}>Build it</Button>
      )}
    >
      {isOurs && building.lines.length > 0 && (isRunning || building.trouble) && <pre ref={output} className="output">{building.lines.join('\n')}</pre>}
      {isOurs && !isRunning && (
        <p className={building.trouble ? 'bad' : 'note'} role="status">
          {building.trouble ? `Nothing was built: ${building.trouble}` : 'Built. It’s in the list above.'}
        </p>
      )}
    </Block>
  );
}

/** Makes the keyboard's layers what the next build starts a new keyboard with. */
export function NewTemplate({ board }: { board: Board }) {
  const { shell } = useHere();
  const { status, page } = useStore();
  const [changes, setChanges] = useState(0);
  const [kind, setKind] = useState('patch');
  const [note, setNote] = useState('');
  const [last, setLast] = useState<{ words: string; isBad: boolean } | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const template = useAnswer<{ version: string; next: { kind: string; version: string }[] }>(
    { do: 'template' }, `${changes} ${status!.settings.firmware} ${status!.building.isRunning}`,
  );
  if (!template) return null;
  const make = async () => {
    setIsBusy(true);
    try {
      const { version } = await shell.ask<{ version: string }>({ do: 'releaseTemplate', board: board.id, kind, note });
      setLast({ words: `The template is ${version} now. The next build has it.`, isBad: false });
      setNote('');
    } catch (why) {
      setLast({ words: alone(messageOf(why)), isBad: true });
    }
    setIsBusy(false);
    setChanges(changes + 1);
  };
  return (
    <Block title="New template" words={`Makes this keyboard’s layers what new firmware starts a keyboard with. It’s ${template.version} now`}>
      <ul className="rows">
        <li>
          <span className="what">Version</span>
          <Segments
            label="Version" options={template.next.map((next) => ({ value: next.kind, title: next.version }))} on={kind} onPick={setKind}
          />
        </li>
        <li>
          <span className="what">What has changed</span>
          <span className="note"><Text value={note} aria-label="What has changed" onType={setNote} onDone={setNote} /></span>
        </li>
        <li>
          <span className="what" />
          <Button isSmall disabled={isBusy || board.stage !== 'ready' || note.trim() === ''} onClick={() => void make()}>Make it the template</Button>
        </li>
      </ul>
      {!!page?.edits.length && <p className="note">What isn’t saved to the keyboard yet doesn’t come along.</p>}
      {last && <p className={last.isBad ? 'bad' : 'note'} role="status">{last.words}</p>}
    </Block>
  );
}
