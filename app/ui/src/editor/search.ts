// Finds a keycode by what the user types: its name, what it does or what's on its key.

import type { Code } from '../types.ts';

export interface Group {
  title: string;
  codes: Code[];
  /** how many there are, if they aren't all listed */
  all?: number;
}

/** How many are listed when nothing's typed, in a group, and at most when something is. */
const FEW = 12;
const MOST = 60;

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

/** `whole` are the groups to list all of. */
export function search(groups: Group[], typed: string, whole: string[] = []): Group[] {
  if (!typed.trim()) {
    return groups.map(({ title, codes }) => {
      const isCut = codes.length > FEW && !whole.includes(title);
      return isCut ? { title, codes: codes.slice(0, FEW), all: codes.length } : { title, codes };
    });
  }
  // some of the user's own are in one of QMK's groups too, maybe under another name
  const seen: string[] = [];
  const found = groups
    .flatMap(({ title, codes }) => codes.map((code) => ({ code, group: title })))
    .flatMap(({ code, group }) => {
      const fits = rank(code, group, typed);
      if (fits === null || seen.some((name) => isCalled(code, name))) return [];
      seen.push(code.name);
      return [{ code, fits }];
    })
    // it's a stable sort: those that fit as well stay as they're listed, with what's rarely used last
    .sort((a, b) => a.fits - b.fits);
  return found.length > 0 ? [{ title: '', codes: found.slice(0, MOST).map(({ code }) => code) }] : [];
}
