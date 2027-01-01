import { Button, Segments } from '../controls.tsx';
import type { Input } from '../types.ts';

interface Props {
  input: Input & { type: 'mods' };
  own: string[];
  title: string;
  onSet(value: string[]): void;
}

/** Some modifiers, at least one, all from the same side. */
export function ModsInput({ input: { left, right }, own, title, onSet }: Props) {
  const isRight = right.some(({ value }) => own.includes(value));
  const side = isRight ? right : left;
  const turn = (value: string) => {
    const next = own.includes(value) ? own.filter((one) => one !== value) : [...own, value];
    if (next.length > 0) onSet(next);
  };
  return (
    <div className="chips" role="group" aria-label={title}>
      {side.map(({ value, title: words }) => (
        <Button key={value} title={words} aria-label={words} aria-pressed={own.includes(value)} isOn={own.includes(value)} onClick={() => turn(value)}>{words.split(' ')[0]}</Button>
      ))}
      <Segments
        label="Side" on={isRight} options={[{ value: false, title: 'left' }, { value: true, title: 'right' }]}
        onPick={(to) => {
          const other = to ? right : left;
          if (to !== isRight) onSet(own.map((one) => other[side.findIndex(({ value }) => value === one)]!.value));
        }}
      />
    </div>
  );
}
