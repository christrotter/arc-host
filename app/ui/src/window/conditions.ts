// How things are, in a few words, for wherever that's said.

import { type State, hasSeveral } from '../store.ts';
import type { Board, Health } from '../types.ts';
import { alone } from '../words.ts';

/** `kind` gives it a colour: `ready`, `warn`, `trouble`, or none. */
export interface Condition {
  words: string;
  kind: string;
}

const NOT_RUNNING = 'Host service not running';

/** How a board is. Without one it's not there. */
export function stateOf(board: Board | undefined, { service, status }: State): Condition {
  if (service === 'unknown') return { words: 'Connecting...', kind: '' };
  if (service === 'gone') return { words: NOT_RUNNING, kind: 'trouble' };
  if (status?.away) return { words: `Device in use by another app: ${status.away}`, kind: 'trouble' };
  if (!board) return { words: 'Not plugged in', kind: '' };
  switch (board.stage) {
    case 'starting':
      return { words: 'Connecting...', kind: '' };
    case 'loading':
      return { words: 'Reading device...', kind: '' };
    case 'restarting':
      return { words: 'Starting...', kind: '' };
    case 'writingOther':
      return { words: 'Writing split half: leave cable plugged in', kind: 'warn' };
    case 'flashing':
      return { words: 'Getting firmware', kind: 'warn' };
    case 'trouble':
      return { words: alone(board.trouble ?? 'device error'), kind: 'trouble' };
    case 'ready':
      return board.warning ? { words: alone(board.warning), kind: 'trouble' } : { words: 'Connected', kind: 'ready' };
  }
}

/** The same for the keyboard on show, or why there's none. */
export function keyboardIs(board: Board | undefined, state: State): Condition {
  const now = stateOf(board, state);
  if (board || state.service !== 'here' || state.status?.away) return now;
  return { ...now, words: state.status?.boards.length ? 'No keyboard plugged in' : 'No devices detected' };
}

/** The background service, as the top of the window has it. */
export function serviceIs({ service, status }: State): Condition {
  if (service === 'unknown') return { words: 'Connecting...', kind: '' };
  if (service === 'gone' || !status) return { words: NOT_RUNNING, kind: 'trouble' };
  if (Object.values(status.allowed).includes('no')) return { words: 'Permission missing', kind: 'warn' };
  return { words: 'Running', kind: 'ready' };
}

/** With two keyboards, whether it's the one in use. */
export const useOf = (board: Board, state: State) =>
  board.product !== 'keyboard' || !hasSeveral(state) ? '' : board.isActive ? 'Active' : 'Not active';

/** `fine` is what there is to say when nothing's wrong with it. */
export function healthOf({ state, why }: Health, fine: string): Condition {
  const kind = state === 'fine' ? 'ready' : state === 'warning' ? 'warn' : (state ?? '');
  return { words: why ? alone(why) : state === null ? 'Not asked yet' : fine, kind };
}

export function wledOf({ service, status }: State): Condition {
  if (service !== 'here' || !status) return { words: NOT_RUNNING, kind: '' };
  return status.wled.address ? healthOf(status.wled, 'Connected') : { words: 'Not set up', kind: '' };
}

/** A board with nothing on it. */
export function bareOf({ status }: State): Condition {
  const now = status?.bare;
  if (!now) return { words: '', kind: '' };
  if (now.isOver) return now.isBad ? { words: 'Install incomplete', kind: 'trouble' } : { words: 'Done', kind: 'ready' };
  return now.isByHand ? { words: 'Action needed', kind: 'warn' } : { words: 'Installing', kind: 'warn' };
}
