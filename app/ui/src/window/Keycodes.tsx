// The keycodes under a name of their own, by what they do. The search finds QMK's too, as those can have a led and words
// of the user's own.

import { useMemo, useState } from 'react';

import { useHere, useStore } from '../context.ts';
import { Button, Popover, Text } from '../controls.tsx';
import { Remove, Reset, Sections } from '../editor/Fields.tsx';
import { search } from '../editor/search.ts';
import type { Code, Editor, Keycodes as Listed, Named } from '../types.ts';
import { alone } from '../words.ts';
import { Bad, Item, Side, Swatch } from './Side.tsx';

const NONE: Listed = { groups: [], kinds: [] };

export function KeycodeList() {
  const { store } = useHere();
  const { page, about, keycode } = useStore();
  const [typed, setTyped] = useState('');
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const { groups, kinds } = page?.keycodes ?? NONE;
  const shown = useMemo(() => {
    const own: { title: string; codes: Code[] }[] = groups.map(({ title, all }) => ({ title, codes: all }));
    if (!typed.trim()) return own;
    // one that's made of others has no name to put anything under
    const theirs = (about?.keycodes ?? []).map(({ title, codes }) => ({ title, codes: codes.filter(({ name }) => !name.includes('(')) }));
    return search([...own, ...theirs], typed);
  }, [groups, about, typed]);
  const list = (
    <Side
      label="Keycodes" on={keycode}
      head={<Text value={typed} autoFocus placeholder="Search yours and QMK’s" aria-label="Search keycodes" data-search onType={setTyped} />}
      foot={(
        <Button disabled={kinds.length === 0} isOn={!!anchor} onClick={(event) => setAnchor(event.currentTarget.getBoundingClientRect())}>
          Add a keycode
        </Button>
      )}
    >
      {shown.map(({ title, codes }) => (
        <div key={title}>
          {title && <h2>{title}</h2>}
          {codes.map((code) => <Row key={code.name} code={code} isOn={code.name === keycode} onShow={() => store.showKeycode(code.name)} />)}
        </div>
      ))}
      {page?.keycodes && shown.length === 0 && (
        <p className="none">{typed.trim() ? 'There’s no such keycode.' : 'None yet.'}</p>
      )}
    </Side>
  );
  return (
    <>
      {list}
      {anchor && (
        <Popover anchor={anchor} title="Add a keycode" onClose={() => setAnchor(null)}>
          <header><h1>Add a keycode<small>Then any key can have it</small></h1></header>
          <div className="body"><Add kinds={kinds} onDone={() => setAnchor(null)} /></div>
        </Popover>
      )}
    </>
  );
}

function Row({ code, isOn, onShow }: { code: Code | Named; isOn: boolean; onShow(): void }) {
  const { uses, isChanged, isEdited, hasProblem, colour } = { uses: 0, isChanged: false, isEdited: false, hasProblem: false, ...code };
  return (
    <Item
      id={code.name} title={code.name} words={code.title} isOn={isOn} isEdited={isEdited} onShow={onShow}
      picture={<Swatch colour={colour ?? null} />}
      signs={(
        <>
          {hasProblem && <Bad title="It doesn’t work" />}
          {isChanged && <span className="sign" title="It isn’t as it was made">◆</span>}
          {uses > 0 && <span className="sign" title={`Used ${uses === 1 ? 'once' : `${uses} times`}`}>{uses}</span>}
        </>
      )}
    />
  );
}

/** A name, and what it's to do. The core says why it can't have a name. */
function Add({ kinds, onDone }: { kinds: Listed['kinds']; onDone(): void }) {
  const { store } = useHere();
  const [name, setName] = useState('');
  const [why, setWhy] = useState<string | null>(null);
  const add = async (kind: string) => {
    const wrong = await store.tryEdit({ do: 'add', at: { keycode: name }, kind });
    if (wrong === null) onDone();
    else setWhy(wrong);
  };
  return (
    <div className="picker">
      <Text
        value={name} autoFocus placeholder="A name for it" aria-label="Name"
        onType={(text) => {
          setName(text);
          setWhy(null);
        }}
      />
      {why && <p className="bad">{alone(why)}</p>}
      <div className="choices kinds" role="group" aria-label="What it does">
        {kinds.map(({ kind, title, words }) => (
          <button key={kind} type="button" className="choice" disabled={!name.trim()} title={words} onClick={() => void add(kind)}>
            <span className="cap">{title}</span>
            <span className="words">{words}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

export function KeycodePage() {
  const { page } = useStore();
  const editor = page?.keycode ? page.editor : null;
  return (
    <main className="main">
      {editor ? <Shown key={page!.keycode} editor={editor} /> : (
        <div className="empty">
          <h1>Pick a keycode, or add one</h1>
          <p>One of your own has a name, and does what no single key does: it types a text, runs a macro, or does one thing tapped and another held.</p>
        </div>
      )}
    </main>
  );
}

function Shown({ editor }: { editor: Editor }) {
  const { store } = useHere();
  const { title, words, sections, reset, uses } = editor;
  /** the template has it, and this keyboard doesn't */
  const isGone = sections.length === 0;
  return (
    <>
      <header>
        <h1>{title}</h1>
        <span className="when">{words}</span>
        {!isGone && <Reset editor={editor} />}
      </header>
      <div className="scrolled">
        <div className="narrow">
          {isGone && (
            <p className="line-up">
              It came with the keyboard, and was taken out.
              <Button onClick={() => reset && store.edit(reset)}>Put it back</Button>
            </p>
          )}
          <Sections editor={editor} />
          {!isGone && (
            <section className="section">
              <h2>Where it’s used</h2>
              {uses.length === 0 && <p className="note">Nowhere yet. A key gets it on the Keyboard page.</p>}
              <ul className="uses">
                {uses.map(({ at, title: where }) => (
                  <li key={JSON.stringify(at)}><button type="button" className="go" onClick={() => store.goTo(at)}>{where}</button></li>
                ))}
              </ul>
            </section>
          )}
          <Remove editor={editor} />
        </div>
      </div>
    </>
  );
}
