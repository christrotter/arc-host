// Firmware for a board: what there is, and installing it. It takes two clicks, and then it has the page. The service says what
// the user has to know and do.

import { type ReactNode, useEffect, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import { installOf } from '../store.ts';
import type { Board, Build, Remark } from '../types.ts';
import { alone } from '../words.ts';
import { Block } from './Page.tsx';

/** A list of builds can be long, and it's the last ones that matter. */
const FEW = 5;

export const messageOf = (why: unknown) => (why instanceof Error ? why.message : String(why));

interface StepsProps {
  title: string;
  all: string[];
  done: number;
  isBad?: boolean;
  /** what the user has to do */
  asks?: string;
  children?: ReactNode;
}

/** Something that goes on for a while, with all of the page to itself. */
export function Steps({ title, all, done, isBad, asks, children }: StepsProps) {
  return (
    <section className="running" aria-label={title}>
      <h1>{title}</h1>
      <ol>
        {all.map((step, i) => (
          <li key={step} aria-current={i === done ? 'step' : undefined} className={names({ done: i < done, at: i === done, bad: isBad && i === done })}>{step}</li>
        ))}
      </ol>
      {asks && <p className="prompt" role="status"><b>Action needed</b>{asks}</p>}
      {children}
    </section>
  );
}

/** The install that runs, or how the last one ended. */
export function Installing({ onAgain }: { onAgain(build: Pick<Build, 'id' | 'title' | 'isOlder'>): void }) {
  const { store, shell } = useHere();
  const state = useStore();
  const { now, ended } = installOf(state)!;
  const stop = () => shell.ask({ do: 'stopInstall' }).catch((why) => store.tell(messageOf(why)));
  if (now) {
    const { title, steps, done, isByHand, words, isLong, canCancel } = now;
    return (
      <Steps title={`Installing ${title ?? 'firmware'}`} all={steps} done={done} asks={isByHand ? words : undefined}>
        {!isByHand && <progress value={isLong ? state.written : undefined} aria-label={steps[done]} />}
        {!isByHand && <p className="note" role="status">Leave the cable plugged in.</p>}
        {canCancel && <div className="ends"><Button onClick={stop}>Cancel</Button></div>}
      </Steps>
    );
  }
  const { firmware, title, words, isDone, isBad } = ended!;
  return (
    <section className="running" aria-label="Install">
      <h1>{isDone ? `${title} installed` : 'Install incomplete'}</h1>
      {words && <p className={names({ bad: isBad })} role="status">{words}</p>}
      <div className="ends">
        {!isDone && <Button onClick={() => onAgain({ id: firmware, title, isOlder: false })}>Try again</Button>}
        <Button look="main-one" onClick={stop}>Done</Button>
      </div>
    </section>
  );
}

interface AskProps {
  board: string;
  name: string;
  build: Pick<Build, 'id' | 'title' | 'isOlder'>;
  onClose(): void;
}

/** The second click. It says what the page hasn't said, such as what would get lost. */
export function Ask({ board, name, build: { id, title, isOlder }, onClose }: AskProps) {
  const { shell } = useHere();
  const [remarks, setRemarks] = useState<Remark[] | null>(null);
  const [trouble, setTrouble] = useState<string | null>(null);
  const [isBegun, setIsBegun] = useState(false);
  useEffect(() => {
    let isOver = false;
    shell.ask<Remark[]>({ do: 'lookOver', board, firmware: id }).then(
      (all) => void (isOver || setRemarks(all)),
      (why) => void (isOver || setTrouble(messageOf(why))),
    );
    return () => {
      isOver = true;
    };
  }, [shell, board, id]);
  const install = async () => {
    setIsBegun(true);
    try {
      await shell.ask({ do: 'install', board, firmware: id, accepted: remarks!.map(({ words }) => words) });
      onClose();
    } catch (why) {
      setTrouble(messageOf(why));
      setIsBegun(false);
    }
  };
  const shown = remarks?.filter(({ isKnown, stops }) => stops || !isKnown) ?? [];
  const isStopped = !!remarks?.some(({ stops }) => stops);
  return (
    <section className="running" aria-label="Install">
      <h1>Install {title} on {name}?</h1>
      {shown.length > 0 && <ul className="remarks">{shown.map(({ words, stops }) => <li key={words} className={names({ bad: stops })}>{words}</li>)}</ul>}
      {trouble && <p className="bad" role="status">{alone(trouble)}</p>}
      <div className="ends">
        <Button onClick={onClose}>Cancel</Button>
        {!isStopped && (
          <Button look={isOlder ? undefined : 'main-one'} className={names({ careful: isOlder })} disabled={!remarks || isBegun} onClick={() => void install()}>
            {isOlder ? 'Install older version' : 'Install'}
          </Button>
        )}
      </div>
    </section>
  );
}

/** What there is to install on a board. */
export function Firmware({ board, onInstall }: { board: Board; onInstall(build: Build): void }) {
  const { told, status } = useStore();
  const { install, building, settings } = status!;
  const [isWhole, setIsWhole] = useState(false);
  // one from a file is from before there was only the folder
  const all = useAnswer<Build[]>({ do: 'firmware', board: board.id }, `${told} ${building.isRunning} ${settings.firmware}`)?.filter(({ isOpened }) => !isOpened);
  // one with something wrong says what's in the way
  const isBusy = (board.stage !== 'ready' && board.stage !== 'trouble') || !!install.now;
  const shown = all?.filter((one, i) => isWhole || i < FEW || one.isOn);
  const isNewest = !!all?.[0]?.isOn;
  return (
    <Block title="Firmware" words={board.version && (isNewest ? `${board.version}, up to date` : `${board.version} installed`)}>
      <ul className="lines">
        {shown?.map((one) => (
          <li key={one.id}>
            <b>{one.title}</b>
            <span className="note">{one.words}</span>
            <span className="inline">
              {one.isOn && <span className="note">{one.isOn}</span>}
              {one.isOn !== INSTALLED && (
                <Button
                  isSmall look={one.isOlder ? undefined : 'main-one'} className={names({ careful: one.isOlder })} disabled={isBusy}
                  onClick={() => onInstall(one)}
                >
                  {one.isOlder ? 'Install older version' : 'Install'}
                </Button>
              )}
            </span>
          </li>
        ))}
        {all?.length === 0 && <li className="note">No firmware.</li>}
      </ul>
      {!!shown && shown.length < all!.length && <Button isSmall look="plain" onClick={() => setIsWhole(true)}>Show all {all!.length}</Button>}
    </Block>
  );
}

/** What the service says of one that's on the whole board. */
const INSTALLED = 'Installed';
