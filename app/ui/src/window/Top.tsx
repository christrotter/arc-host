import { useEffect, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Popover, Segments, names } from '../controls.tsx';
import type { State } from '../store.ts';
import { THEMES } from '../theme.ts';
import type { AppSettings, Board } from '../types.ts';

/** How a board is, in a few words. */
export function stateOf(board: Board | undefined, { service, status }: State): { words: string; kind: string } {
  if (service === 'unknown') return { words: 'Connecting…', kind: '' };
  if (service === 'gone') return { words: 'The service isn’t running', kind: 'trouble' };
  if (status?.away) return { words: `Not in use: ${status.away}`, kind: 'trouble' };
  if (!board) return { words: 'Not plugged in', kind: '' };
  switch (board.stage) {
    case 'starting':
      return { words: 'Connecting…', kind: '' };
    case 'loading':
      return { words: 'Reading what’s on it…', kind: '' };
    case 'trouble':
      return { words: board.trouble ?? 'Something’s wrong', kind: 'trouble' };
    case 'ready':
      return board.warning ? { words: board.warning, kind: 'trouble' } : { words: 'Connected', kind: 'ready' };
  }
}

/** The bar that the window is moved by. */
export function Top() {
  const state = useStore();
  const { status, board, service } = state;
  const { shell, store } = useHere();
  const now = status?.boards.find(({ id }) => id === board?.id);
  const { words, kind } = stateOf(now, state);
  useEffect(() => void shell.state(words, kind), [shell, words, kind]);
  return (
    <header className="top" data-tauri-drag-region>
      <span className="name" data-tauri-drag-region>Arc Host</span>
      <Menu title="Boards" className={names({ state: true, [kind]: kind })} label={words}>
        {() => <Boards state={state} />}
      </Menu>
      {service === 'gone' && (
        <Button isSmall onClick={() => shell.start().catch((why) => store.tell(String(why)))}>Start it</Button>
      )}
      <span className="grow" data-tauri-drag-region />
      <Menu title="How it looks" label="Look">{() => <Looks />}</Menu>
    </header>
  );
}

interface MenuProps {
  title: string;
  label: string;
  className?: string;
  children(close: () => void): React.ReactNode;
}

/** A button with a box under it. */
export function Menu({ title, label, className, children }: MenuProps) {
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const close = () => setAnchor(null);
  return (
    <>
      <Button
        look="plain" className={className} isOn={!!anchor} aria-expanded={!!anchor} data-menu={title}
        onClick={({ currentTarget }) => setAnchor(anchor ? null : currentTarget.getBoundingClientRect())}
      >
        {label}
      </Button>
      {anchor && (
        <Popover anchor={anchor} title={title} isUnder spares={`[data-menu="${title}"]`} onClose={close}>
          <header><h1>{title}</h1></header>
          <div className="body">{children(close)}</div>
        </Popover>
      )}
    </>
  );
}

/** What's plugged in. With two keyboards, the user says which one is in use. */
function Boards({ state }: { state: State }) {
  const { shell, store } = useHere();
  const boards = state.status?.boards ?? [];
  const keyboards = boards.filter(({ product }) => product === 'keyboard').length;
  return (
    <ul className="boards-there">
      {boards.map((board) => {
        const { words, kind } = stateOf(board, state);
        return (
          <li key={board.serial}>
            <b>{board.product === 'keyboard' ? 'Keyboard' : 'Pedals'}</b>
            {keyboards > 1 && board.product === 'keyboard' && <span className="note">{(board.id ?? board.serial).slice(0, 8)}…</span>}
            <span className={names({ state: true, [kind]: kind })}>{keyboards > 1 && board.isActive ? `${words}, in use` : words}</span>
            <span className="note">{board.version && `Firmware ${board.version}`}</span>
            {keyboards > 1 && board.product === 'keyboard' && !board.isActive && (
              <Button isSmall onClick={() => shell.ask({ do: 'pick', board: board.id }).catch((why: Error) => store.tell(why.message))}>
                Use this one
              </Button>
            )}
          </li>
        );
      })}
      {boards.length === 0 && <li className="note">Nothing is plugged in.</li>}
    </ul>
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
    <>
      <div className="choices" role="radiogroup" aria-label="Theme">
        {THEMES.map(({ id, name }) => (
          <button
            key={id} type="button" role="radio" aria-checked={id === on.id} className={names({ choice: true, on: id === on.id })}
            onClick={() => store.set({ theme: id })}
          >
            <span className="words">{name}</span>
          </button>
        ))}
      </div>
      <div className="line-up">
        <Segments label="Light or dark" options={APPEARANCES} on={appearance} onPick={(value) => store.set({ appearance: value })} />
      </div>
    </>
  );
}
