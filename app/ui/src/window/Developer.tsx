// For whoever has the firmware's folder: building it, and the layers that it starts a keyboard with.

import { useLayoutEffect, useRef, useState } from 'react';

import { useAnswer, useHere, useStore } from '../context.ts';
import { Button, Segments, Text } from '../controls.tsx';
import { titleOf } from '../store.ts';
import { alone } from '../words.ts';
import { messageOf } from './Firmware.tsx';
import { Block, Page } from './Page.tsx';
import { Item, Side } from './Side.tsx';

const PAGES = ['Build', 'Templates'] as const;

export function DeveloperPage() {
  const [on, setOn] = useState<(typeof PAGES)[number]>('Build');
  return (
    <>
      <Side label="Developer" on={on}>
        {PAGES.map((page) => <Item key={page} id={page} title={page} words="" isOn={page === on} onShow={() => setOn(page)} />)}
      </Side>
      <Page title={on}>{on === 'Build' ? <Builds /> : <Templates />}</Page>
    </>
  );
}

/** With the script that comes with the firmware. Nothing is installed. */
function Builds() {
  const { store, shell } = useHere();
  const { building, products } = useStore().status!;
  const { isRunning, trouble, version, lines } = building;
  const output = useRef<HTMLPreElement>(null);
  const last = lines.at(-1);
  useLayoutEffect(() => {
    if (output.current) output.current.scrollTop = output.current.scrollHeight;
  }, [last, lines.length]);
  const ask = (request: { do: string } & Record<string, unknown>) => void shell.ask(request).catch((why) => store.tell(messageOf(why)));
  return products.map(({ product, name }) => {
    const isOurs = building.product === product;
    const isOver = isOurs && !isRunning;
    const words = isOver && (trouble ? <span className="bad" role="status">Build failed: {trouble}</span> : <span role="status">{version ?? 'Firmware'} built</span>);
    return (
      <Block key={product} title={name} words={words}>
        <div className="inline">
          <Button look="main-one" disabled={isRunning} onClick={() => ask({ do: 'build', pedals: product === 'pedals' })}>Build</Button>
          {isOurs && isRunning && <Button onClick={() => ask({ do: 'stopBuild' })}>Cancel</Button>}
        </div>
        {isOurs && lines.length > 0 && (isRunning || trouble) && <pre ref={output} className="output">{lines.join('\n')}</pre>}
      </Block>
    );
  });
}

/** The keyboard's layers become what the next build starts a new keyboard with. */
function Templates() {
  const { shell } = useHere();
  const state = useStore();
  const { board, status } = state;
  const [times, setTimes] = useState(0);
  const [isOpen, setOpen] = useState(false);
  const [kind, setKind] = useState('patch');
  const [note, setNote] = useState('');
  const [trouble, setTrouble] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const template = useAnswer<{ version: string; next: { kind: string; version: string }[] }>({ do: 'template' }, `${times} ${status!.settings.firmware}`);
  const isThere = status!.boards.some(({ id, stage }) => id === board?.id && stage === 'ready');
  const create = async () => {
    setIsBusy(true);
    try {
      await shell.ask({ do: 'releaseTemplate', board: board!.id, kind, note });
      setNote('');
      setTrouble(null);
      setOpen(false);
    } catch (why) {
      setTrouble(alone(messageOf(why)));
    }
    setIsBusy(false);
    setTimes(times + 1);
  };
  if (!template) return <p className="note">No template in the firmware folder.</p>;
  return (
    <Block title={status!.products[0]!.name} words={template.version}>
      <div className="inline"><Button isOn={isOpen} aria-expanded={isOpen} disabled={!isThere} onClick={() => setOpen(!isOpen)}>New version…</Button></div>
      {isOpen && board && (
        <ul className="lines">
          <li><b>Copy from</b><span>{titleOf(board, state)}</span></li>
          <li>
            <b>Version</b>
            <Segments label="Version" options={template.next.map((next) => ({ value: next.kind, title: next.version }))} on={kind} onPick={setKind} />
          </li>
          <li>
            <b>What changed</b>
            <Text value={note} aria-label="What changed" onType={setNote} />
            <Button look="main-one" disabled={isBusy || !isThere || !note.trim()} onClick={() => void create()}>Create</Button>
          </li>
        </ul>
      )}
      {trouble && <p className="bad" role="status">{trouble}</p>}
    </Block>
  );
}
