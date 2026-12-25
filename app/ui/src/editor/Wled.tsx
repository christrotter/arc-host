// The input for where WLED is, which can be asked right away whether it's there.

import { useEffect, useState } from 'react';

import { useHere } from '../context.ts';
import { Button, Text, names } from '../controls.tsx';
import type { Health } from '../types.ts';
import { type Condition, healthOf } from '../window/conditions.ts';

interface Props {
  address: string | null;
  title: string;
  isWrong?: boolean;
  onSet(address: string | null): void;
}

export function WledInput({ address, title, isWrong, onSet }: Props) {
  const { shell } = useHere();
  const [found, setFound] = useState<Condition | null>(null);
  useEffect(() => setFound(null), [address]);
  const test = () => {
    setFound({ words: 'Asking…', kind: '' });
    shell.ask<Health & { words: string }>({ do: 'wled', address }).then(
      ({ words, ...health }) => {
        const { words: how, kind } = healthOf(health, '');
        setFound({ words: [words, how].filter(Boolean).join('. '), kind });
      },
      (why: Error) => setFound({ words: why.message, kind: 'trouble' }),
    );
  };
  return (
    <>
      <div className="line-up">
        <Text
          value={address ?? ''} aria-label={title} placeholder="192.168.1.20 or wled-desk.local" isWrong={isWrong}
          onDone={(text) => onSet(text.trim() || null)}
        />
        <Button isSmall disabled={!address} onClick={test}>Test</Button>
        <Button isSmall disabled={!address} title="Its own page, in the browser" onClick={() => void shell.browse(`http://${address}`)}>Open</Button>
      </div>
      {found && <p className={names({ state: true, [found.kind]: found.kind })} role="status">{found.words}</p>}
    </>
  );
}
