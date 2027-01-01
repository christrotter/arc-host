// A log's lines: JSON on each.

export const LEVELS = ['error', 'warning', 'info', 'debug'] as const;
export type Level = (typeof LEVELS)[number];

export interface Line {
  /** when it was, in seconds since 1970. Null if the line doesn't say */
  at: number | null;
  /** null if the line doesn't say, as in a log without them */
  level: Level | null;
  /** what it's about. Lines from before there were tags have none */
  tags: string[];
  text: string;
  /** the board, what it's about, what it was, and what goes with that */
  cells: string[];
  /** the line itself */
  raw: string;
}

export type Kind = 'service' | 'build' | 'savetest';

export const KINDS: { value: Kind; title: string }[] = [
  { value: 'service', title: 'Service' },
  { value: 'build', title: 'Builds' },
  { value: 'savetest', title: 'Save tests' },
];

/** The files of a log, the newest first. Those that are full have a number before their ending, the last one 1. */
export function filesOf(kind: Kind, names: string[]): string[] {
  const numbered = names.flatMap((name) => {
    const [first, number, ending] = name.split('.');
    if (first !== kind) return [];
    return number === 'jsonl' && ending === undefined ? [[0, name] as const] : ending === 'jsonl' && Number(number) > 0 ? [[Number(number), name] as const] : [];
  });
  return numbered.sort(([a], [b]) => a - b).map(([, name]) => name);
}

const shown = (value: unknown) => (typeof value === 'string' ? value : JSON.stringify(value));

/** Everything that a line says, for the one that the user looks at. */
export function details({ raw }: Line): [name: string, value: string][] {
  try {
    const all = Object.entries(JSON.parse(raw) as Record<string, unknown>);
    return all.filter(([, value]) => value !== null).map(([name, value]) => [name, name === 'tags' && Array.isArray(value) ? value.join(', ') : shown(value)]);
  } catch {
    return [['', raw]];
  }
}

function lineOf(raw: string, nameOf: (board: string) => string): Line {
  try {
    const { time, level, tags: about, board, text, ...more } = JSON.parse(raw) as Record<string, unknown>;
    const rest = Object.entries(more).filter(([, value]) => value !== null).map(([name, value]) => `${name} ${shown(value)}`);
    const tags = Array.isArray(about) ? about.map(String) : [];
    const words = text === undefined ? '' : shown(text);
    // `arc savetest` writes seconds, the others a date
    const at = typeof time === 'number' ? time : Date.parse(String(time)) / 1000;
    return {
      at: Number.isFinite(at) ? at : null, level: LEVELS.find((one) => one === level) ?? null, tags, text: words, raw,
      cells: [board ? nameOf(String(board)) : '', tags.join(' '), words, rest.join(', ')],
    };
  } catch {
    // one that was cut off, by a computer without power for one
    return { at: null, level: null, tags: [], text: raw, cells: ['', '', raw, ''], raw };
  }
}

/** The lines of a file or a part of one. `nameOf` is what a board is called. */
export const read = (text: string, nameOf: (board: string) => string): Line[] =>
  text.split('\n').filter(Boolean).map((raw) => lineOf(raw, nameOf));

/** What the user wants to see of a log. */
export interface Filter {
  levels: ReadonlySet<Level>;
  /** none is all of them */
  tags: ReadonlySet<string>;
}

export const FIRST_FILTER: Filter = { levels: new Set(['error', 'warning', 'info']), tags: new Set() };

/** Those that aren't there come in, the others go. */
export function toggled<T>(all: ReadonlySet<T>, one: T): Set<T> {
  const now = new Set(all);
  if (!now.delete(one)) now.add(one);
  return now;
}

/** The lines that are wanted and have what's typed in them. One that doesn't say its level is there whatever those are. */
export function filtered(lines: Line[], { levels, tags }: Filter, typed = ''): Line[] {
  const wanted = typed.trim().toLowerCase();
  return lines.filter((line) =>
    (!line.level || levels.has(line.level)) && (tags.size === 0 || line.tags.some((tag) => tags.has(tag)))
    && (!wanted || line.cells.some((cell) => cell.toLowerCase().includes(wanted))));
}

/** What the lines are about, by name. */
export const tagsOf = (lines: Line[]): string[] => [...new Set(lines.flatMap(({ tags }) => tags))].sort();

/** The lines in some time, which is in seconds. */
export const during = (lines: Line[], [from, to]: readonly [number, number]): Line[] =>
  lines.filter(({ at }) => at !== null && at >= from && at <= to);

/** The line that a mark on a graph is of. The mark has whole seconds. */
export const lineAt = (lines: Line[], { at, words }: { at: number; words: string }): Line | undefined =>
  lines.find((line) => line.at !== null && Math.floor(line.at) === at && line.text.includes(words));

/** A text in parts, every other one being what's searched for. */
export function marked(text: string, typed: string): string[] {
  const wanted = typed.trim().toLowerCase();
  if (!wanted) return [text];
  const [parts, low]: [string[], string] = [[], text.toLowerCase()];
  let from = 0;
  for (let at = low.indexOf(wanted); at >= 0; at = low.indexOf(wanted, from)) {
    parts.push(text.slice(from, at), text.slice(at, at + wanted.length));
    from = at + wanted.length;
  }
  return [...parts, text.slice(from)];
}

export const sizeOf = (bytes: number) => (bytes < 1e6 ? `${Math.max(1, Math.round(bytes / 1000))} KB` : `${(bytes / 1e6).toFixed(1)} MB`);
