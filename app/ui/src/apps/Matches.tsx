import { useState } from 'react';

import { Button } from '../controls.tsx';
import type { Match } from '../types.ts';
import { AppPicker } from './AppPicker.tsx';
import { Picture } from './Picture.tsx';
import { useNames } from './useApps.ts';

/** The apps and sites that a layer is for. */
export function Matches({ matches, onSet }: { matches: Match[]; onSet(value: Match[]): void }) {
  const [isAdding, setAdding] = useState(false);
  return (
    <>
      <ul className="matches">
        {matches.map((match) => (
          <Item key={JSON.stringify(match)} match={match} onRemove={() => onSet(matches.filter((one) => one !== match))} />
        ))}
      </ul>
      {isAdding ? (
        <AppPicker
          onPick={({ match }) => {
            setAdding(false);
            if (!matches.some((one) => JSON.stringify(one) === JSON.stringify(match))) onSet([...matches, match]);
          }}
          onCancel={() => setAdding(false)}
        />
      ) : (
        <div><Button isSmall onClick={() => setAdding(true)}>Add an app or site</Button></div>
      )}
    </>
  );
}

function Item({ match, onRemove }: { match: Match; onRemove(): void }) {
  const [title] = useNames([match]);
  return (
    <li>
      <Picture match={match} />
      <span className="words" title={match.bundleId ?? match.exe}>{title}</span>
      <Button look="plain" isSmall onClick={onRemove}>Remove</Button>
    </li>
  );
}
