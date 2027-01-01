// A board that was just made, with nothing on it yet: a bootloader and firmware go on. The service says what it's doing and
// what the user has to do.

import { useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import type { Build } from '../types.ts';
import { Steps, messageOf } from './Firmware.tsx';
import { Block, Page } from './Page.tsx';

export function NewBoard() {
  const { store, shell } = useHere();
  const { bare, building, settings } = useStore().status!;
  const [picked, setPicked] = useState<string | null>(null);
  const all = useAnswer<Build[]>({ do: 'firmware' }, `${building.isRunning} ${settings.firmware}`)?.filter(({ isOpened }) => !isOpened);
  const on = all?.find(({ id }) => id === picked) ?? all?.[0];
  const ask = (request: { do: string } & Record<string, unknown>) => void shell.ask(request).catch((why) => store.tell(messageOf(why)));
  if (bare) {
    const { words, steps, done, isByHand, canWrite, canStop, isOver, isBad } = bare;
    const title = !isOver ? 'Setting up a new board' : isBad ? 'Install incomplete' : 'New board ready';
    return (
      <Page title="New board">
        <Steps title={title} all={steps} done={done} isBad={isBad} asks={isByHand ? words : undefined}>
          {!isByHand && !isOver && <progress aria-label={steps[done]} />}
          {!isByHand && words && <p className={names({ bad: isBad })} role="status">{words}</p>}
          <div className="ends">
            {canStop && !isOver && <Button onClick={() => ask({ do: 'stopBare' })}>Cancel</Button>}
            {canWrite && <Button look="main-one" onClick={() => ask({ do: 'writeBare' })}>Install</Button>}
            {isOver && <Button look="main-one" onClick={() => ask({ do: 'stopBare' })}>Done</Button>}
          </div>
        </Steps>
      </Page>
    );
  }
  return (
    <Page title="New board">
      <Block title="Firmware">
        <p>Use this to set up a new board. Process adds the bootloader and firmware.</p>
        <div className="inline">
          <select className="field-text" aria-label="Firmware" value={on?.id ?? ''} disabled={!on} onChange={({ target }) => setPicked(target.value)}>
            {all?.map(({ id, title, words }) => <option key={id} value={id}>{title} ({words})</option>)}
            {!on && <option value="">No firmware.</option>}
          </select>
          <Button look="main-one" disabled={!on} onClick={() => ask({ do: 'bare', firmware: on!.id })}>Start</Button>
        </div>
      </Block>
    </Page>
  );
}
