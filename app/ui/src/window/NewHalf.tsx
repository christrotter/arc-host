// Half of a new keyboard, with nothing on it yet: a bootloader and firmware go on. The service says what it's doing and what
// the user has to do.

import { useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, names } from '../controls.tsx';
import type { Build } from '../types.ts';
import { bareOf } from './conditions.ts';
import { messageOf } from './Firmware.tsx';
import { Block, Page } from './Page.tsx';

/** The newest builds. An older one is for a keyboard that had it before. */
const FEW = 4;

export function NewHalf() {
  const { store, shell } = useHere();
  const state = useStore();
  const { bare, building, settings } = state.status!;
  const [picked, setPicked] = useState<string | null>(null);
  const all = useAnswer<Build[]>({ do: 'firmware' }, `${building.isRunning} ${settings.firmware}`);
  const on = all?.find(({ id }) => id === picked) ?? all?.[0];
  const ask = (request: { do: string } & Record<string, unknown>) => void shell.ask(request).catch((why) => store.tell(messageOf(why)));
  const begin = () => ask({ do: 'bare', firmware: on!.id });
  return (
    <Page title="New half" state={bareOf(state)}>
      <p className="note">
        For half of a keyboard that was just made, with nothing on it. It gets a bootloader and firmware. A half with something on it is
        left as it is.
      </p>
      {bare && (
        <section className={names({ install: true, 'by-hand': bare.isByHand })} aria-label="New half">
          <ol className="way">
            {bare.steps.map((step, i) => (
              <li
                key={step} aria-current={i === bare.done && !bare.isOver ? 'step' : undefined}
                className={names({ done: i < bare.done, at: i === bare.done, bad: i === bare.done && bare.isBad })}
              >
                {step}
              </li>
            ))}
          </ol>
          <p className={names({ bad: bare.isBad })} role="status">{bare.words}</p>
          {!bare.isByHand && !bare.isOver && <progress aria-label="Busy" />}
          {(bare.canWrite || bare.canStop) && (
            <div className="line-up">
              {bare.canWrite && <Button isSmall look="main-one" onClick={() => ask({ do: 'writeBare' })}>Write it</Button>}
              {bare.canStop && <Button isSmall onClick={() => ask({ do: 'stopBare' })}>{bare.isOver ? 'Dismiss' : 'Stop'}</Button>}
            </div>
          )}
        </section>
      )}
      <Block title="Firmware" words="What goes on it">
        <ul className="rows" role="radiogroup" aria-label="Firmware">
          {all?.slice(0, FEW).map((one) => (
            <li key={one.id}>
              <label className="line-up">
                <input
                  type="radio" name="firmware" checked={one === on} disabled={!!bare && !bare.isOver} onChange={() => setPicked(one.id)}
                />
                <span>{one.title}</span>
                <span className="note">{one.words}</span>
              </label>
            </li>
          ))}
          {all?.length === 0 && <li className="note">None yet. Build it on the keyboard’s page.</li>}
        </ul>
        <p><Button look="main-one" disabled={!on || (!!bare && !bare.isOver)} onClick={begin}>Begin</Button></p>
      </Block>
    </Page>
  );
}
