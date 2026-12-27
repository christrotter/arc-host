// The first time that the app is opened on a computer: what has to be turned on, and what can be allowed.

import { useStore } from '../context.ts';
import { Button } from '../controls.tsx';
import { stateOf } from './conditions.ts';
import { Block, Page, State } from './Page.tsx';
import { Allowances, Service } from './Settings.tsx';

export function Welcome({ onDone }: { onDone(): void }) {
  const state = useStore();
  const { status, board, service } = state;
  const isHere = service === 'here';
  const keyboard = status?.boards.find(({ id }) => id === board?.id) ?? status?.boards.find(({ product }) => product === 'keyboard');
  const isReady = isHere && keyboard?.stage === 'ready';
  return (
    <Page title="Welcome to Arc Host" isWhole>
      <p>Your layers and settings are on the keyboard, so there’s nothing to bring over from another computer.</p>
      <Service />
      {isHere && (
        <Block title="Your keyboard">
          <ul className="rows">
            <li><State {...stateOf(keyboard, state)} /></li>
            {status?.away && <li><p className="note">Another program has the keyboard. Quit that, and Arc Host takes over.</p></li>}
            {!keyboard && !status?.away && <li><p className="note">Plug it in, and its layers are here.</p></li>}
          </ul>
        </Block>
      )}
      {isHere && status?.allowed.site !== 'not here' && (
        <>
          <p className="note">You don’t need the rest for typing or for apps’ layers. It’s on the Settings page too.</p>
          <Allowances />
        </>
      )}
      <Button {...(isReady && { look: 'main-one' as const })} onClick={onDone}>{isReady ? 'Show my keyboard' : 'Not now'}</Button>
    </Page>
  );
}
