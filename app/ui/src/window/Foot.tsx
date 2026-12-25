import { useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import type { At, Look } from '../types.ts';
import { Menu } from './Top.tsx';

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`;

/** How many aren't saved, and how many of those can't be until the user has decided something. */
function countEdits(all: number, refused: number) {
  const need = `need${refused === 1 ? 's' : ''} a decision`;
  if (refused === 0) return count(all, 'change');
  return refused === all ? `${count(all, 'change')} ${need}` : `${count(all, 'change')}, ${refused} ${need}`;
}

/** What isn't on the keyboard yet, and what to do with it. */
export function Foot({ onGo }: { onGo(at: At): void }) {
  const { store } = useHere();
  const state = useStore();
  const { page, canUndo, canRedo, isSaving, progress, notice, trouble } = state;
  const edits = page?.edits ?? [];
  const problems = page?.problems ?? [];
  const refused = edits.filter((edit) => edit.refused);
  const isThere = store.isThere();
  const why = !isThere ? 'The keyboard isn’t there' : refused.length > 0 ? 'Not before the decision' : undefined;
  return (
    <footer className="foot">
      {edits.length > 0 ? (
        <Menu title="Not saved yet" label={countEdits(edits.length, refused.length)} className={names({ bad: refused.length > 0 })}>
          {(close) => <Edits page={page!} onGo={(at) => (close(), onGo(at))} />}
        </Menu>
      ) : (
        <span className="notice">{page && 'Everything is on the keyboard'}</span>
      )}
      {problems.length > 0 && (
        <Menu title="What doesn’t work" label={count(problems.length, 'problem')} className="bad">
          {(close) => <Problems page={page!} onGo={(at) => (close(), onGo(at))} />}
        </Menu>
      )}
      <span className={names({ notice: true, grow: true, bad: notice?.isBad || !!trouble })} role="status">
        {isSaving ? <progress value={progress} aria-label="Saving" /> : (notice?.text ?? (page && trouble))}
        {!isSaving && notice && <Button look="plain" isSmall onClick={store.dismiss}>Dismiss</Button>}
      </span>
      <Button look="plain" disabled={!canUndo} title="⌘Z" onClick={store.undo}>Undo</Button>
      <Button look="plain" disabled={!canRedo} title="⇧⌘Z" onClick={store.redo}>Redo</Button>
      <Button disabled={edits.length === 0} title="Takes back all that isn’t saved. Undo brings it back" onClick={store.discard}>
        Discard
      </Button>
      <Button look="main-one" disabled={edits.length === 0 || isSaving || !!why} title={why ?? '⌘S'} onClick={store.save}>
        {isSaving ? 'Saving…' : 'Save to the keyboard'}
      </Button>
    </footer>
  );
}

/** A place's name, which goes there if it's on a layer that's still there. */
function Go({ page, at, title, onGo }: { page: Look; at: At; title: string; onGo(at: At): void }) {
  if (!page.layers.some(({ name }) => name === at.layer)) return <b>{title}</b>;
  return <button type="button" className="go" onClick={() => onGo(at)}>{title}</button>;
}

function Edits({ page, onGo }: { page: Look; onGo(at: At): void }) {
  const { store } = useHere();
  return (
    <ul className="review">
      {page.edits.map(({ at, title, was, now, refused, theirs }) => (
        <li key={JSON.stringify(at)}>
          <span className="line-up">
            <Go page={page} at={at} title={title} onGo={onGo} />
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
      {page.problems.map(({ at, title, why }, i) => (
        <li key={i}>
          <Go page={page} at={at} title={title} onGo={onGo} />
          <span>{why}</span>
        </li>
      ))}
    </ul>
  );
}
