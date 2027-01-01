import { type ReactNode, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Popover, names } from '../controls.tsx';
import type { At, Look } from '../types.ts';
import { Saves } from './Backups.tsx';

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`;

/** How many aren't saved, and how many of those can't be until the user has decided something. */
function countEdits(all: number, refused: number) {
  const changes = count(all, 'unsaved change');
  return refused === 0 ? changes : `${changes}, ${count(refused, 'conflict')}`;
}

interface Props {
  /** what a page has at the left and the right of it */
  left?: ReactNode;
  right?: ReactNode;
  /** nothing on the page is saved to the keyboard, so it's only there while something else isn't saved */
  isSpare?: boolean;
}

/** What isn't on the keyboard yet, and what to do with it. It's at the top of every page, where the eye is. */
export function Changes({ left, right, isSpare }: Props) {
  const { store } = useHere();
  const state = useStore();
  const { page, making, canUndo, canRedo, isSaving, progress, notice, trouble } = state;
  const edits = page?.edits ?? [];
  const problems = page?.problems ?? [];
  const refused = edits.filter((edit) => edit.refused);
  const isThere = store.isThere();
  const why = !isThere ? 'No keyboard plugged in.' : undefined;
  const restarts = !!page?.restarts;
  const said = notice?.text ?? (page && trouble);
  const message = (isSaving || said) && (
    <p className={names({ notice: true, bad: notice?.isBad || !!trouble })} role="status">
      {isSaving ? <progress value={progress} aria-label="Saving" /> : said}
      {!isSaving && notice && <Button look="plain" isSmall onClick={store.dismiss}>Dismiss</Button>}
    </p>
  );
  if (isSpare && edits.length === 0) return message ? <header className="changes">{message}</header> : null;
  return (
    <header className="changes">
      <div className="about">{left}</div>
      <div className="saving" role="group" aria-label="Changes">
        {making ? <span /> : edits.length > 0 ? (
          <Menu look="plain" title="Unsaved changes" label={countEdits(edits.length, refused.length)} className={names({ bad: refused.length > 0 })}>
            {(close) => <Edits page={page!} onGo={(at) => (close(), store.goTo(at))} />}
          </Menu>
        ) : (
          <span className="notice">{page && 'Saved.'}</span>
        )}
        {!making && problems.length > 0 && (
          <Menu look="plain" title="Problems" label={count(problems.length, 'problem')} className="bad">
            {(close) => <Problems page={page!} onGo={(at) => (close(), store.goTo(at))} />}
          </Menu>
        )}
        <Button disabled={!canUndo} title="⌘Z" onClick={store.undo}>Undo</Button>
        <Button disabled={!canRedo} title="⇧⌘Z or ⌘Y" onClick={store.redo}>Redo</Button>
        <Menu title="Load previous save" label="Load previous save" disabled={!!making || !isThere}>
          {(close) => <Saves board={state.board?.id ?? null} hasChanges={edits.length > 0} onDone={close} />}
        </Menu>
        <Button
          look="main-one" disabled={edits.length === 0 || !!making || refused.length > 0 || isSaving || !!why} onClick={store.save}
          title={why ?? (restarts ? '⌘S. Keyboard unavailable during restart...' : '⌘S')}
        >
          {isSaving ? 'Saving...' : restarts ? 'Save and restart' : 'Save to keyboard'}
        </Button>
      </div>
      <div className="shows">{right}</div>
      {message}
    </header>
  );
}

interface MenuProps {
  title: string;
  label: string;
  className?: string;
  look?: 'plain';
  disabled?: boolean;
  children(close: () => void): ReactNode;
}

/** A button with a box under it. */
function Menu({ title, label, className, look, disabled, children }: MenuProps) {
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const close = () => setAnchor(null);
  return (
    <>
      <Button
        look={look} disabled={disabled} className={className} isOn={!!anchor} aria-expanded={!!anchor} data-menu={title}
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

/** A place's name, which goes there if there's still something. */
function Go({ at, title, isThere, onGo }: { at: At; title: string; isThere: boolean; onGo(at: At): void }) {
  if (!isThere) return <b>{title}</b>;
  return <button type="button" className="go" onClick={() => onGo(at)}>{title}</button>;
}

function Edits({ page, onGo }: { page: Look; onGo(at: At): void }) {
  const { store } = useHere();
  return (
    <ul className="review">
      {page.edits.map(({ at, title, was, now, refused, theirs, isThere }) => (
        <li key={JSON.stringify(at)}>
          <span className="line-up">
            <Go at={at} title={title} isThere={isThere} onGo={onGo} />
            <span className="grow" />
            {theirs && <Button isSmall onClick={() => store.edit({ do: 'keep', at })}>Keep local changes</Button>}
            <Button isSmall onClick={() => store.edit({ do: 'drop', at })}>{theirs ? 'Use remote changes' : 'Discard'}</Button>
          </span>
          <span className="was-now"><s>{was}</s> → <b>{now}</b></span>
          {refused && <span className="bad">{refused}{theirs && `: ${theirs}`}</span>}
        </li>
      ))}
    </ul>
  );
}

function Problems({ page, onGo }: { page: Look; onGo(at: At): void }) {
  return (
    <ul className="review">
      {page.problems.map(({ at, title, why, isThere }, i) => (
        <li key={i}>
          <Go at={at} title={title} isThere={isThere} onGo={onGo} />
          <span>{why}</span>
        </li>
      ))}
    </ul>
  );
}
