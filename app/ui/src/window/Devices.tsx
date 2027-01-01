// The boards and WLED: each one's firmware, what it's set to, and what there is to know about it.

import { useEffect, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import { Reset, Sections } from '../editor/Fields.tsx';
import { type Part, type State, boardsOf, deviceOf, hasSeveral, installOf, isPedalStuck, keyOf, titleOf } from '../store.ts';
import type { At, Board, Build, Editor, Row, Template as Made } from '../types.ts';
import { Backups } from './Backups.tsx';
import { bareOf, stateOf, useOf, wledOf } from './conditions.ts';
import { Ask, Firmware, Installing } from './Firmware.tsx';
import { NewBoard } from './NewBoard.tsx';
import { Block, Page, Tabs } from './Page.tsx';
import { Item, Side } from './Side.tsx';

/** One that has been unplugged is still on show, with what it said last. */
const isThere = (board: Board, { status }: State) => !!status?.boards.includes(board);

const conditionOf = (board: Board, state: State) => stateOf(isThere(board, state) ? board : undefined, state);

const Dot = ({ kind }: { kind: string }) => <span className={names({ picture: true, dot: true, [kind]: kind })} />;

const STUCK = { words: 'In bootloader', kind: 'warn' };

export function DeviceList() {
  const { store } = useHere();
  const state = useStore();
  const on = deviceOf(state);
  const wled = wledOf(state);
  const install = installOf(state);
  return (
    <Side label="Devices" on={typeof on === 'string' ? on : keyOf(on)}>
      {boardsOf(state).map((board) => {
        const { words, kind } = conditionOf(board, state);
        return (
          <Item
            key={keyOf(board)} id={keyOf(board)} title={titleOf(board, state)} words={(kind === 'ready' && useOf(board, state)) || words}
            isOn={board === on} picture={<Dot kind={kind} />} onShow={() => store.showDevice(keyOf(board))}
          />
        );
      })}
      {install?.isAway && (
        <Item
          id="install" title={install.name} words={STUCK.words} isOn={on === 'install'} picture={<Dot kind={STUCK.kind} />}
          onShow={() => store.showDevice(install.board)}
        />
      )}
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
          id="bare" title="New board" words={bareOf(state).words} isOn={on === 'bare'} picture={<Dot kind={bareOf(state).kind} />}
          onShow={() => store.showDevice('bare')}
        />
      )}
    </Side>
  );
}

export function DevicePage() {
  const state = useStore();
  const on = deviceOf(state);
  const install = installOf(state);
  /** what the user is asked about, after the first click */
  const [asking, setAsking] = useState<{ board: string; build: Pick<Build, 'id' | 'title' | 'isOlder'> } | null>(null);
  const id = on === 'install' ? install!.board : typeof on === 'string' ? null : on.id;
  // whoever goes on to another one has thought better of it
  useEffect(() => setAsking(null), [id]);
  if (on === 'bare') return <NewBoard />;
  if (on === 'pedal') return <StuckPedal />;
  if (on === 'wled') return <Wled />;
  const name = on === 'install' ? install!.name : titleOf(on, state);
  if (id && state.service === 'here') {
    if (asking?.board === id && !install?.now) return <Page title={name}><Ask {...asking} name={name} onClose={() => setAsking(null)} /></Page>;
    if (install?.board === id) return <Page title={name}><Installing onAgain={(build) => setAsking({ board: id, build })} /></Page>;
  }
  if (on === 'install') return <Page title={name} state={STUCK}>{null}</Page>;
  return <BoardPage key={keyOf(on)} board={on} onInstall={(build) => setAsking({ board: id!, build })} />;
}

/** The user has started it too early: an install only takes one that's begun after it. */
const StuckPedal = () => <Page title="Pedals" state={STUCK}><p>Unplug the pedals and plug them back in.</p></Page>;

function BoardPage({ board, onInstall }: { board: Board; onInstall(build: Build): void }) {
  const { store, shell } = useHere();
  const state = useStore();
  const { page, part } = state;
  const isKeyboard = board.product === 'keyboard';
  const isHere = isThere(board, state);
  const isSpare = isKeyboard && hasSeveral(state) && isHere && !board.isActive;
  const canAsk = board.id !== null && board.id === state.board?.id && state.service === 'here';
  const hasFirmware = !!state.status?.settings.firmware;
  const tabs: Part[] = [...(hasFirmware ? ['Firmware' as const] : []), ...(isKeyboard ? ['Config' as const] : []), 'Other'];
  const wanted = part === 'Haptic' ? 'Config' : part;
  const on = tabs.includes(wanted) ? wanted : tabs[0]!;
  const pick = () => shell.ask({ do: 'pick', board: board.id }).catch((why: Error) => store.tell(why.message));
  const condition = conditionOf(board, state);
  // it's made from what comes with the firmware, so it's there without the folder too
  const template = on === tabs[0] && canAsk && page?.template?.upgrade && <Template key={page.template.upgrade.to} upgrade={page.template.upgrade} />;
  return (
    <Page
      title={tabs.length === 1 ? titleOf(board, state) : undefined} tabs={tabs.length > 1 && <Tabs all={tabs} on={on} onPick={store.showPart} />}
      state={condition.kind === 'ready' ? undefined : condition}
      more={isSpare && board.id && <Button onClick={pick}>Use this keyboard</Button>}
    >
      {on === 'Firmware' && isHere && board.id && <Firmware board={board} onInstall={onInstall} />}
      {template}
      {on === 'Firmware' && canAsk && <Backups board={board} />}
      {on === 'Config' && canAsk && page?.editor && <Config board={board} editor={page.editor} isHaptic={part === 'Haptic'} />}
      {on === 'Other' && <Other board={board} canShow={canAsk && isHere} />}
    </Page>
  );
}

const nameOf = (at: At) => JSON.stringify(at);

function Config({ board, editor, isHaptic }: { board: Board; editor: Editor; isHaptic: boolean }) {
  const { store } = useHere();
  const { sought } = useStore();
  const { sections } = editor;
  // from the list of changes: it's on one of the two
  useEffect(() => {
    const at = sought && nameOf(sought);
    const its = at && sections.find(({ tabs }) => tabs.some(({ fields }) => fields.some((field) => nameOf(field.at) === at)));
    if (its) store.showPart(its.column ? 'Haptic' : 'Config');
  }, [sought, sections, store]);
  const inColumn = (column: string) => sections.filter((one) => one.column === column);
  const isOfHaptic = ({ input }: Row) => input.type === 'haptic';
  const box = (section: (typeof sections)[number], only?: (row: Row) => boolean) => (
    <Block key={section.title} title={section.title}><Sections editor={{ sections: [{ ...section, title: '' }] }} only={only} /></Block>
  );
  return (
    <>
      <div className="heads">
        <Tabs all={['General', 'Haptic']} on={isHaptic ? 'Haptic' : 'General'} onPick={(tab) => store.showPart(tab === 'Haptic' ? 'Haptic' : 'Config')} />
        <Reset editor={editor} />
      </div>
      {!isHaptic && (
        <>
          {board.usb === 'left' && <p className="prompt">USB is on the left half. Use the right half for best trackball performance.</p>}
          <div className="side-by-side">{inColumn('').map((section) => box(section))}</div>
        </>
      )}
      {isHaptic && (
        <>
          <div className="haptics"><Sections editor={{ sections: inColumn('haptic').map((section) => ({ ...section, title: '' })) }} only={isOfHaptic} isOpen /></div>
          <div className="side-by-side">{inColumn('haptic').map((section) => box({ ...section, title: 'Feedback' }, (row) => !isOfHaptic(row)))}</div>
          <h2 className="part">Hardware</h2>
          <div className="side-by-side">
            {inColumn('hardware').map((section) => (
              <section key={section.title} className="box" aria-label={section.title}><Sections editor={{ sections: [{ ...section, title: '' }] }} /></section>
            ))}
          </div>
        </>
      )}
    </>
  );
}

const settings = (count: number) => (count === 1 ? '1 setting changes' : `${count} settings change`);

/** The firmware has a later version of what the setup was made from. */
function Template({ upgrade: { to, count, clashes, notes } }: { upgrade: NonNullable<Made['upgrade']> }) {
  const { store } = useHere();
  /** what the later version is to have its way with, of what the user has changed as well */
  const [taken, setTaken] = useState<At[]>([]);
  const all = taken.map(nameOf);
  const turn = (at: At, isTaken: boolean) =>
    setTaken([...taken.filter((one) => nameOf(one) !== nameOf(at)), ...(isTaken ? [at] : [])]);
  return (
    <Block
      title="Template" words={[`${to} available`, count > 0 && settings(count)].filter(Boolean).join('. ')}
      more={<Button isSmall onClick={() => store.edit({ do: 'upgrade', take: taken })}>Update</Button>}
    >
      {notes.map((text) => <p key={text} className="note">{text}</p>)}
      {clashes.length > 0 && (
        <>
          <p>You changed {clashes.length}{count > 0 && ' more'}. Keep yours or use new:</p>
          <ul className="clashes">
            {clashes.map(({ at, title, ours, theirs }) => (
              <li key={nameOf(at)}>
                <b>{title}</b>
                <div className="choices" role="radiogroup" aria-label={title}>
                  <Kept title="Yours" words={ours} isOn={!all.includes(nameOf(at))} onPick={() => turn(at, false)} />
                  <Kept title="New" words={theirs} isOn={all.includes(nameOf(at))} onPick={() => turn(at, true)} />
                </div>
              </li>
            ))}
          </ul>
        </>
      )}
    </Block>
  );
}

function Kept({ title, words, isOn, onPick }: { title: string; words: string; isOn: boolean; onPick(): void }) {
  return (
    <button type="button" role="radio" aria-checked={isOn} className={names({ choice: true, on: isOn })} onClick={onPick}>
      <span className="cap">{title}</span>
      <span className="words">{words}</span>
    </button>
  );
}

function Other({ board, canShow }: { board: Board; canShow: boolean }) {
  const { store, shell } = useHere();
  const turn = (which: string, on: boolean) =>
    void shell.ask({ do: 'demo', board: board.id, on, ...(on && { which }) }).catch((why: Error) => store.tell(why.message));
  return (
    <>
      {board.product === 'pedals' && (
        <p className="note">What each pedal does, and its led, is on the Keyboard page with every layer. There’s nothing to set for the pedals as a whole.</p>
      )}
      {canShow && board.demos && (
        <Block title="Demo">
          <div className="inline">
            {board.demos.all.map(({ which, title, cannot: why }) => (
              <span key={which} className="inline">
                <Button
                  isOn={board.demo === which} aria-pressed={board.demo === which} disabled={!!why || board.stage !== 'ready'}
                  onClick={() => turn(which, board.demo !== which)}
                >
                  {title}
                </Button>
                {why && <span className="note">{why}</span>}
              </span>
            ))}
          </div>
        </Block>
      )}
      <Block title="About">
        <table className="about-board">
          <thead><tr><th />{board.sides.map((side) => <th key={side}>{side}</th>)}</tr></thead>
          <tbody>
            {board.facts.map(({ title, left, right, isWrong }) => (
              <tr key={title} className={names({ bad: isWrong })}><th>{title}</th><td>{left}</td><td>{right}</td></tr>
            ))}
          </tbody>
        </table>
      </Block>
    </>
  );
}

function Wled() {
  const state = useStore();
  const { page } = state;
  const wled = wledOf(state);
  return (
    <Page title="WLED" state={wled}>
      {state.service === 'here' && page?.editor && <section className="box" aria-label="Address"><Sections editor={page.editor} /></section>}
    </Page>
  );
}
