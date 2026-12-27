import { type ReactNode, useState } from 'react';

import { shortcut } from '../computer.ts';
import { useHere, useStore } from '../context.ts';
import { Button, Popover, names } from '../controls.tsx';
import { hasSeveral, keyOf } from '../store.ts';
import type { At, Look } from '../types.ts';

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`;

/** How many aren't saved, and how many of those can't be until the user has decided something. */
function countEdits(all: number, refused: number) {
  const need = `need${refused === 1 ? 's' : ''} a decision`;
  if (refused === 0) return count(all, 'change');
  return refused === all ? `${count(all, 'change')} ${need}` : `${count(all, 'change')}, ${refused} ${need}`;
}

/** What isn't on the keyboard yet, and what to do with it. */
export function Foot() {
  const { store } = useHere();
  const state = useStore();
  const { page, canUndo, canRedo, isSaving, progress, notice, trouble } = state;
  const edits = page?.edits ?? [];
  const problems = page?.problems ?? [];
  const refused = edits.filter((edit) => edit.refused);
  const isThere = store.isThere();
  const why = !isThere ? 'The keyboard isn’t there' : refused.length > 0 ? 'Not before the decision' : undefined;
  const restarts = !!page?.restarts;
  /** which one, if there are two */
  const which = state.board && hasSeveral(state) ? keyOf(state.board).slice(0, 8) : null;
  return (
    <footer className="foot">
      {edits.length > 0 ? (
        <Menu title="Not saved yet" label={countEdits(edits.length, refused.length)} className={names({ bad: refused.length > 0 })}>
          {(close) => <Edits page={page!} onGo={(at) => (close(), store.goTo(at))} />}
        </Menu>
      ) : (
        <span className="notice">{page && `Everything is on ${which ?? 'the keyboard'}`}</span>
      )}
      {problems.length > 0 && (
        <Menu title="What doesn’t work" label={count(problems.length, 'problem')} className="bad">
          {(close) => <Problems page={page!} onGo={(at) => (close(), store.goTo(at))} />}
        </Menu>
      )}
      <span className={names({ notice: true, grow: true, bad: notice?.isBad || !!trouble })} role="status">
        {isSaving ? <progress value={progress} aria-label="Saving" /> : (notice?.text ?? (page && trouble))}
        {!isSaving && notice && <Button look="plain" isSmall onClick={store.dismiss}>Dismiss</Button>}
      </span>
      <Button look="plain" disabled={!canUndo} title={shortcut('Z')} onClick={store.undo}>Undo</Button>
      <Button look="plain" disabled={!canRedo} title={shortcut('Z', true)} onClick={store.redo}>Redo</Button>
      <Button disabled={edits.length === 0} title="Takes back all that isn’t saved. Undo brings it back" onClick={store.discard}>
        Discard
      </Button>
      <Button
        look="main-one" disabled={edits.length === 0 || isSaving || !!why} onClick={store.save}
        title={why ?? (restarts ? `${shortcut('S')}. The keyboard can’t type for a few seconds then` : shortcut('S'))}
      >
        {isSaving ? 'Saving…' : restarts ? `Save and restart ${which ?? 'it'}` : `Save to ${which ?? 'the keyboard'}`}
      </Button>
    </footer>
  );
}

interface MenuProps {
  title: string;
  label: string;
  className?: string;
  children(close: () => void): ReactNode;
}

/** A button with a box under it. */
function Menu({ title, label, className, children }: MenuProps) {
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
            {theirs && <Button isSmall onClick={() => store.edit({ do: 'keep', at })}>Keep mine</Button>}
            <Button isSmall onClick={() => store.edit({ do: 'drop', at })}>{theirs ? 'Use theirs' : 'Take back'}</Button>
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
