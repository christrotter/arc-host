// The input for where WLED is. It can be looked for, and asked right away whether it's there.

import { useEffect, useState } from 'react';

import { useHere } from '../context.ts';
import { Button, Text, names } from '../controls.tsx';
import type { Health } from '../types.ts';
import { type Condition, healthOf } from '../window/conditions.ts';
import { alone } from '../words.ts';

interface Props {
  address: string | null;
  title: string;
  isWrong?: boolean;
  onSet(address: string | null): void;
}

export function WledInput({ address, title, isWrong, onSet }: Props) {
  const { shell } = useHere();
  const [busy, setBusy] = useState<'looking' | 'asking' | null>(null);
  const [all, setAll] = useState<string[]>([]);
  const [said, setSaid] = useState<Condition | null>(null);
  useEffect(() => setSaid(null), [address]);
  const failed = (why: Error) => setSaid({ words: alone(why.message), kind: 'trouble' });
  const find = () => {
    setBusy('looking');
    setSaid(null);
    const use = (found: string[]) => {
      setAll(found);
      if (found.length === 0) setSaid({ words: 'No WLED found.', kind: '' });
    };
    void shell.ask<string[]>({ do: 'findWled' }).then(use, failed).then(() => setBusy(null));
  };
  const test = () => {
    setBusy('asking');
    setSaid(null);
    const use = ({ words, ...health }: Health & { words: string }) => {
      const { words: how, kind } = healthOf(health, '');
      setSaid({ words: [words, how].filter(Boolean).join('. '), kind });
    };
    void shell.ask<Health & { words: string }>({ do: 'wled', address }).then(use, failed).then(() => setBusy(null));
  };
  return (
    <>
      <div className="line-up">
        <Text
          value={address ?? ''} aria-label={title} placeholder="wled-desk.local" isWrong={isWrong}
          onDone={(text) => onSet(text.trim() || null)}
        />
        <Button isSmall disabled={!!busy} onClick={find}>{busy === 'looking' ? 'Searching...' : 'Find WLED'}</Button>
        <Button isSmall disabled={!address || !!busy} onClick={test}>{busy === 'asking' ? 'Testing...' : 'Test'}</Button>
        <Button isSmall disabled={!address} title={address ? `http://${address}` : undefined} onClick={() => void shell.browse(`http://${address}`)}>Open</Button>
      </div>
      {all.length > 0 && (
        <div className="line-up" role="radiogroup" aria-label="Found">
          {all.map((one) => <Button key={one} isSmall role="radio" aria-checked={one === address} isOn={one === address} onClick={() => onSet(one)}>{one}</Button>)}
        </div>
      )}
      {said && <p className={names({ state: true, [said.kind]: said.kind })} role="status">{said.words}</p>}
    </>
  );
}
