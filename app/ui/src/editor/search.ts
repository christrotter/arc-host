// Finds a keycode by what the user types: its name, what it does or what's on its key.

import type { Code } from '../types.ts';

export interface Group {
  title: string;
  codes: Code[];
}

/** How many are listed. Nobody looks through more: they're searched for. */
const MOST = 10;

const plain = (text: string) => text.toLowerCase().replace(/^kc_/, '').replaceAll('_', ' ');

/** Whether a keycode is called this: QMK has more than one name for many. */
export const isCalled = ({ name, also }: Code, called: unknown) => name === called || !!also?.some((other) => other === called);

/** How well a keycode fits, the lower the better. Null if it doesn't. */
function rank(code: Code, group: string, typed: string): number | null {
  const wanted = plain(typed.trim());
  const names = [code.name, ...(code.also ?? [])].map(plain);
  const [title, cap] = [code.title.toLowerCase(), code.cap.toLowerCase()];
  if ([...names, title, cap].includes(wanted)) return 0;
  if (names[0]!.startsWith(wanted)) return 1;
  // one of its words starts like that, or one of its group's
  if ([...names, title, group.toLowerCase()].some((text) => ` ${text}`.includes(` ${wanted}`))) return 2;
  return [...names, title].some((text) => text.includes(wanted)) ? 3 : null;
}

/** The first ones that fit, or of all of them if nothing's typed, and how many more there are. */
export function search(groups: Group[], typed: string): { codes: Code[]; more: number } {
  // some of the user's own are in one of QMK's groups too, maybe under another name
  const seen = new Set<string>();
  const found = groups
    .flatMap(({ title, codes }) => codes.map((code) => ({ code, fits: typed.trim() ? rank(code, title, typed) : 0 })))
    .filter(({ code: { name, also }, fits }) => {
      if (fits === null || seen.has(name) || also?.some((other) => seen.has(other))) return false;
      seen.add(name);
      return true;
    })
    // it's a stable sort: those that fit as well stay as they're listed, with what's rarely used last
    .sort((a, b) => a.fits! - b.fits!);
  return { codes: found.slice(0, MOST).map(({ code }) => code), more: Math.max(0, found.length - MOST) };
}
