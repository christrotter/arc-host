// What a keyboard had before, as this computer has seen it. Loading one only makes changes: they're saved like any others.

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button } from '../controls.tsx';
import type { Backup, Board } from '../types.ts';
import { Block } from './Page.tsx';

const moment = new Intl.DateTimeFormat(undefined, {
  month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', second: '2-digit',
});

/** The newest first. Only the newest that's as the keyboard is now is the current one. */
function useBackups(board: string | null) {
  const { told } = useStore();
  const all = useAnswer<Backup[]>({ do: 'backups', board }, told)?.toReversed();
  const current = all?.find(({ changes }) => changes === 0);
  return all?.map(({ time, changes }) => ({ time, title: moment.format(time * 1000), isCurrent: time === current?.time, canLoad: changes !== null }));
}

/** Back to what's on the keyboard, or to one from before. */
function useLoad() {
  const { store } = useHere();
  return async ({ time, isCurrent }: { time: number; isCurrent: boolean }) => {
    if (isCurrent) return store.discard();
    const why = await store.tryEdit({ do: 'restore', time });
    if (why) store.tell(why);
  };
}

export function Backups({ board }: { board: Board }) {
  const all = useBackups(board.id);
  const load = useLoad();
  return (
    <Block title="Backups">
      <ul className="lines tall">
        {all?.map((one) => (
          <li key={one.time}>
            <b>{one.title}</b>
            <span className="note">{one.isCurrent ? 'Current' : !one.canLoad && 'Can’t be read'}</span>
            {!one.isCurrent && one.canLoad && <Button isSmall onClick={() => void load(one)}>Load</Button>}
          </li>
        ))}
        {all?.length === 0 && <li className="note">No backups.</li>}
      </ul>
    </Block>
  );
}

/** The same as a menu. */
export function Saves({ board, hasChanges, onDone }: { board: string | null; hasChanges: boolean; onDone(): void }) {
  const { store } = useHere();
  const all = useBackups(board);
  const load = useLoad();
  return (
    <ul className="saves">
      {all && hasChanges && !all.some(({ isCurrent }) => isCurrent) && (
        <li><Button look="plain" onClick={() => (store.discard(), onDone())}>Current</Button></li>
      )}
      {all?.map((one) => (
        <li key={one.time}>
          <Button look="plain" disabled={!one.canLoad || (one.isCurrent && !hasChanges)} onClick={() => (void load(one), onDone())}>
            {one.title}{one.isCurrent && ' (current)'}
          </Button>
        </li>
      ))}
      {all?.length === 0 && !hasChanges && <li className="note">No backups.</li>}
    </ul>
  );
}
