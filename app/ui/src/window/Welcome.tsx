// The first time that the app is opened on a computer: what has to be turned on, and what can be allowed.

import { useStore } from '../context.ts';
import { Button } from '../controls.tsx';
import { keyboardIs } from './conditions.ts';
import { Block, Page, State } from './Page.tsx';
import { Permissions, Service } from './Settings.tsx';

export function Welcome({ onDone }: { onDone(): void }) {
  const state = useStore();
  const { status, board, service } = state;
  const isHere = service === 'here';
  const keyboard = status?.boards.find(({ id }) => id === board?.id) ?? status?.boards.find(({ product }) => product === 'keyboard');
  const isReady = isHere && keyboard?.stage === 'ready';
  return (
    <Page title="Welcome to Arc Host" isWhole>
      <p>Your layers and settings are saved on the keyboard. Nothing to import.</p>
      <Service />
      {isHere && (
        <Block title="Devices">
          <ul className="rows">
            <li><State {...keyboardIs(keyboard, state)} /></li>
            {status?.away && <li><p className="note">Keyboard in use by another app. Quit that app to continue.</p></li>}
          </ul>
        </Block>
      )}
      {isHere && (
        <>
          <p className="note">Arc Host needs these permissions to work properly.</p>
          <Permissions />
        </>
      )}
      <Button {...(isReady && { look: 'main-one' as const })} onClick={onDone}>{isReady ? 'Get started' : 'Skip for now'}</Button>
    </Page>
  );
}
