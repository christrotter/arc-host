import { useStore } from '../context.ts';
import { type Legends, Model } from '../model/Model.tsx';
import { boardsOf, nameOf } from '../store.ts';
import type { Look, Open } from '../types.ts';
import { stateOf } from './conditions.ts';
import { State } from './Page.tsx';

/** The pedals under the keyboard, and what they're called. */
export function Pedals({ look, legends, isAway, onOpen }: { look: Look; legends: Legends; isAway: boolean; onOpen(open: Open): void }) {
  const state = useStore();
  const its = boardsOf(state).find(({ product }) => product === 'pedals');
  const now = its && stateOf(state.status?.boards.includes(its) ? its : undefined, state);
  return (
    <div className="boards">
      <Model look={look} isPedals legends={legends} isAway={isAway} onOpen={onOpen} />
      {its && now && <span className="named" title={now.words}><State words={nameOf(its)} kind={now.kind} /></span>}
    </div>
  );
}
