// How things are, in a few words, for wherever that's said.

import { type State, hasSeveral } from '../store.ts';
import type { Board, Health } from '../types.ts';
import { alone } from '../words.ts';

/** `kind` gives it a colour: `ready`, `warn`, `trouble`, or none. */
export interface Condition {
  words: string;
  kind: string;
}

/** How a board is. Without one it's not there. */
export function stateOf(board: Board | undefined, { service, status }: State): Condition {
  if (service === 'unknown') return { words: 'Connecting…', kind: '' };
  if (service === 'gone') return { words: 'The service isn’t running', kind: 'trouble' };
  if (status?.away) return { words: `Not in use: ${status.away}`, kind: 'trouble' };
  if (!board) return { words: 'Not plugged in', kind: '' };
  switch (board.stage) {
    case 'starting':
      return { words: 'Connecting…', kind: '' };
    case 'loading':
      return { words: 'Reading what’s on it…', kind: '' };
    case 'restarting':
      return { words: 'Starting again…', kind: '' };
    case 'writingOther':
      return { words: 'Writing the other half’s firmware: leave the cable in', kind: 'warn' };
    case 'flashing':
      return { words: 'Getting its firmware', kind: 'warn' };
    case 'trouble':
      return { words: alone(board.trouble ?? 'something’s wrong'), kind: 'trouble' };
    case 'ready':
      return board.warning ? { words: alone(board.warning), kind: 'trouble' } : { words: 'Connected', kind: 'ready' };
  }
}

/** With two keyboards, whether it's the one in use. */
export const useOf = (board: Board, state: State) =>
  board.product !== 'keyboard' || !hasSeveral(state) ? '' : board.isActive ? ', in use' : ', not in use';

/** `fine` is what there is to say when nothing's wrong with it. */
export function healthOf({ state, why }: Health, fine: string): Condition {
  const kind = state === 'fine' ? 'ready' : state === 'warning' ? 'warn' : (state ?? '');
  return { words: why ? alone(why) : state === null ? 'Not asked yet' : fine, kind };
}

export function wledOf({ service, status }: State): Condition {
  if (service !== 'here' || !status) return { words: 'The service isn’t running', kind: '' };
  return status.wled.address ? healthOf(status.wled, 'It answers') : { words: 'No address yet', kind: '' };
}

/** A half with nothing on it. */
export function bareOf({ status }: State): Condition {
  const now = status?.bare;
  if (!now) return { words: 'For one with nothing on it', kind: '' };
  if (now.isOver) return now.isBad ? { words: 'Not done', kind: 'trouble' } : { words: 'Done', kind: 'ready' };
  return now.isByHand ? { words: 'Your turn', kind: 'warn' } : { words: 'Busy', kind: 'warn' };
}
