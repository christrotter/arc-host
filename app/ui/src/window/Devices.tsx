// The boards and WLED: how each one is, what it's set to, and what there was before.

import { useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import { Reset, Sections } from '../editor/Fields.tsx';
import { boardsOf, deviceOf, hasSeveral, isPedalStuck, keyOf, titleOf, type State } from '../store.ts';
import type { At, Backup, Board, Editor, Template as Made } from '../types.ts';
import { alone } from '../words.ts';
import { bareOf, stateOf, useOf, wledOf } from './conditions.ts';
import { Builder, Firmware, Installing, NewTemplate } from './Firmware.tsx';
import { NewHalf } from './NewHalf.tsx';
import { Block, Page } from './Page.tsx';
import { Item, Side } from './Side.tsx';

/** One that has been unplugged is still on show, with what it said last. */
const isThere = (board: Board, { status }: State) => !!status?.boards.includes(board);

const conditionOf = (board: Board, state: State) => stateOf(isThere(board, state) ? board : undefined, state);

const Dot = ({ kind }: { kind: string }) => <span className={names({ picture: true, dot: true, [kind]: kind })} />;

export function DeviceList() {
  const { store } = useHere();
  const state = useStore();
  const on = deviceOf(state);
  const all = boardsOf(state);
  const wled = wledOf(state);
  return (
    <Side label="Devices" on={typeof on === 'string' ? on : keyOf(on)}>
      {all.map((board) => {
        const { words, kind } = conditionOf(board, state);
        const use = useOf(board, state);
        return (
          <Item
            key={keyOf(board)} id={keyOf(board)} title={titleOf(board, state)} words={words + use} isOn={board === on}
            picture={<Dot kind={kind} />} onShow={() => store.showDevice(keyOf(board))}
          />
        );
      })}
      {isPedalStuck(state) && (
        <Item
          id="pedal" title="Pedals" words={STUCK.words} isOn={on === 'pedal'} picture={<Dot kind={STUCK.kind} />}
          onShow={() => store.showDevice('pedal')}
        />
      )}
      <Item
        id="wled" title="WLED" words={wled.words} isOn={on === 'wled'} picture={<Dot kind={wled.kind} />}
        onShow={() => store.showDevice('wled')}
      />
      {state.status?.settings.firmware && (
        <Item
          id="bare" title="New half" words={bareOf(state).words} isOn={on === 'bare'} picture={<Dot kind={bareOf(state).kind} />}
          onShow={() => store.showDevice('bare')}
        />
      )}
    </Side>
  );
}

export function DevicePage() {
  const on = deviceOf(useStore());
  if (on === 'bare') return <NewHalf />;
  if (on === 'pedal') return <StuckPedal />;
  return on === 'wled' ? <Wled /> : <BoardPage key={keyOf(on)} board={on} />;
}

const STUCK = { words: 'In the bootloader', kind: 'warn' };

/** The user has started it too early: an install only takes one that's begun after it. */
function StuckPedal() {
  return (
    <Page title="Pedals" state={STUCK}>
      <p>
        One of the pedals is in its bootloader, but nothing is being installed. Unplug the pedals and plug them in again: they come back as
        they were.
      </p>
      <p className="note">
        To install firmware, click “Install…” on their page first. If you have to start the bootloader yourself, it says “Your turn” when
        it’s time.
      </p>
    </Page>
  );
}

function BoardPage({ board }: { board: Board }) {
  const { store, shell } = useHere();
  const state = useStore();
  const { page } = state;
  const isKeyboard = board.product === 'keyboard';
  const isOnShow = board.id !== null && board.id === state.board?.id;
  const isSpare = isKeyboard && hasSeveral(state) && isThere(board, state) && !board.isActive;
  const canAsk = isOnShow && state.service === 'here';
  const pick = () => shell.ask({ do: 'pick', board: board.id }).catch((why: Error) => store.tell(why.message));
  return (
    <Page
      title={titleOf(board, state)} state={conditionOf(board, state)}
      more={isSpare && board.id && <Button onClick={pick}>Use this one</Button>}
    >
      <Installing board={board} />
      {isSpare && (
        <p className="note">
          Another keyboard is in use, so this one gets no app layers. You can still change and save everything on it. The Keyboard and
          Keycodes pages show this one now.
        </p>
      )}
      {!isKeyboard && (
        <p className="note">What each pedal does, and its led, is on the Keyboard page with every layer. There’s nothing to set for the pedals as a whole.</p>
      )}
      {canAsk && page?.editor && <Settings editor={page.editor} restarts={page.restarts} />}
      {canAsk && <Backups board={board} />}
      {canAsk && page?.template && (
        <Template key={page.template.upgrade?.to} template={page.template} isEdited={page.edits.some(({ at }) => at.template)} />
      )}
      {canAsk && isThere(board, state) && <Demo board={board} />}
      {isThere(board, state) && board.id && <Firmware board={board} />}
      {state.status?.settings.firmware && <Builder product={board.product} />}
      {canAsk && isKeyboard && state.status?.settings.firmware && <NewTemplate board={board} />}
      <Block title="About it">
        <dl className="facts">
          {board.facts.map(({ title, words, isWrong }) => (
            <div key={title}><dt>{title}</dt><dd className={names({ bad: isWrong })}>{words}</dd></div>
          ))}
        </dl>
      </Block>
    </Page>
  );
}

function Settings({ editor, restarts }: { editor: Editor; restarts: boolean }) {
  return (
    <Block title={editor.title} words={editor.words} more={<Reset editor={editor} />}>
      <Sections editor={editor} />
      {restarts && <p className="note">The keyboard starts again when this is saved, and can’t type for a few seconds then.</p>}
    </Block>
  );
}

const moment = new Intl.DateTimeFormat(undefined, {
  month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', second: '2-digit',
});

const UNSAVED = 'It isn’t saved yet: what it changes is in the bar at the bottom.';

/** What a setup from before would change. */
function differences(changes: number | null) {
  if (changes === null) return 'can’t be read';
  if (changes === 0) return 'as it is now';
  return changes === 1 ? '1 thing is different' : `${changes} things are different`;
}

/** Bringing one back only makes changes: they're saved like any others. */
function Backups({ board }: { board: Board }) {
  const { store, shell } = useHere();
  const { told, page } = useStore();
  const all = useAnswer<Backup[]>({ do: 'backups', board: board.id }, told);
  /** why the last one can't be brought back, or whether that left something to save */
  const [last, setLast] = useState<{ why: string } | 'same' | 'changes' | null>(null);
  const restore = async (what: { time: number } | { folder: string }) => {
    const why = await store.tryEdit({ do: 'restore', ...what });
    setLast(why !== null ? { why } : store.get().page?.edits.length === 0 ? 'same' : 'changes');
  };
  const choose = async () => {
    const folder = await shell.folder('Pick a folder with a setup in it').catch((why: unknown) => void store.tell(String(why)));
    if (folder) await restore({ folder });
  };
  return (
    <Block
      title="Backups" words="The last 5 setups that this computer has seen on it"
      more={<Button isSmall onClick={choose}>From a folder…</Button>}
    >
      <ul className="rows">
        {all?.toReversed().map(({ time, changes }) => (
          <li key={time}>
            <span className="what">{moment.format(time * 1000)}</span>
            <span className="note">{board.stage === 'ready' && differences(changes)}</span>
            {!!changes && <Button isSmall onClick={() => void restore({ time })}>Bring it back</Button>}
          </li>
        ))}
        {all?.length === 0 && <li className="note">None yet.</li>}
      </ul>
      {last === 'same' && <p className="note" role="status">The keyboard has all of that already.</p>}
      {last === 'changes' && !!page?.edits.length && <p className="note" role="status">{UNSAVED}</p>}
      {last && typeof last === 'object' && <p className="bad" role="status">{alone(last.why)}</p>}
    </Block>
  );
}

const nameOf = (at: At) => JSON.stringify(at);

/** What the setup was made from. The firmware can come with a later version of that. */
function Template({ template: { from, note, upgrade }, isEdited }: { template: Made; isEdited: boolean }) {
  const { store } = useHere();
  /** what the later version is to have its way with, of what the user has changed as well */
  const [taken, setTaken] = useState<At[]>([]);
  const all = taken.map(nameOf);
  const turn = (at: At, isTaken: boolean) =>
    setTaken([...taken.filter((one) => nameOf(one) !== nameOf(at)), ...(isTaken ? [at] : [])]);
  return (
    <Block
      title="Template" words={from ? `Your setup was made from ${from}` : 'Your setup doesn’t say what it was made from'}
      more={upgrade && <Button isSmall onClick={() => store.edit({ do: 'upgrade', take: taken })}>Upgrade to {upgrade.to}</Button>}
    >
      {note && <p className="note">{note}</p>}
      {isEdited && <p className="note">{UNSAVED}</p>}
      {upgrade && <p>{comesAlong(upgrade.count)}</p>}
      {upgrade?.notes.map((text) => <p key={text} className="note">{text}</p>)}
      {upgrade && upgrade.clashes.length > 0 && (
        <>
          <p>{upgrade.clashes.length === 1 ? 'You’ve changed this one as well.' : `You’ve changed these ${upgrade.clashes.length} as well.`} Say which one stays:</p>
          <ul className="clashes">
            {upgrade.clashes.map(({ at, title, ours, theirs }) => (
              <li key={nameOf(at)}>
                <b>{title}</b>
                <div className="choices" role="radiogroup" aria-label={title}>
                  <Kept title="Yours" words={ours} isOn={!all.includes(nameOf(at))} onPick={() => turn(at, false)} />
                  <Kept title="The new one" words={theirs} isOn={all.includes(nameOf(at))} onPick={() => turn(at, true)} />
                </div>
              </li>
            ))}
          </ul>
        </>
      )}
    </Block>
  );
}

const comesAlong = (count: number) =>
  count === 0 ? 'Its firmware has a later version.'
    : `Its firmware has a later version. ${count === 1 ? '1 thing that you haven’t touched comes' : `${count} things that you haven’t touched come`} along.`;

function Kept({ title, words, isOn, onPick }: { title: string; words: string; isOn: boolean; onPick(): void }) {
  return (
    <button type="button" role="radio" aria-checked={isOn} className={names({ choice: true, on: isOn })} onClick={onPick}>
      <span className="cap">{title}</span>
      <span className="words">{words}</span>
    </button>
  );
}

function Demo({ board }: { board: Board }) {
  const { store, shell } = useHere();
  const turn = (how: { on: boolean; which?: string }) =>
    void shell.ask({ do: 'demo', board: board.id, ...how }).catch((why: Error) => store.tell(why.message));
  if (!board.demos) return null;
  return (
    <Block
      title="Demo" words={board.demos.words}
      more={board.isDemo && <Button isSmall onClick={() => turn({ on: false })}>Stop it</Button>}
    >
      <ul className="rows">
        {board.demos.all.map(({ which, title, words, canStart }) => (
          <li key={which}>
            <span className="what">{title}</span>
            <span className="note">{words}</span>
            <Button
              isSmall disabled={!canStart || board.stage !== 'ready'} aria-label={`Start it: ${title}`}
              onClick={() => turn({ on: true, which })}
            >
              Start it
            </Button>
          </li>
        ))}
      </ul>
    </Block>
  );
}

function Wled() {
  const state = useStore();
  const { page, board } = state;
  const isSpare = !!board && hasSeveral(state) && !board.isActive;
  return (
    <Page title="WLED" state={wledOf(state)}>
      <Installing board={null} />
      {state.service === 'here' && page?.editor && (
        <Block title="Where it is" words={`${board && hasSeveral(state) ? titleOf(board, state) : 'The keyboard'} keeps this, so every computer finds it`}>
          <Sections editor={page.editor} />
          {isSpare && <p className="note">That keyboard isn’t in use. The strip goes by the one that is.</p>}
        </Block>
      )}
      <p className="note">
        A strip with WLED shows the layer that’s on, the meeting keys and the trackball’s modes, and sleeps when the keyboard does.
      </p>
    </Page>
  );
}
