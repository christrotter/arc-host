// A log's lines, whichever way the file has them: JSON on each line, or columns with a first line that names them.

export const LEVELS = ['error', 'warning', 'info', 'debug'] as const;
export type Level = (typeof LEVELS)[number];

export interface Line {
  /** when it was, as the file says it: a date, or seconds since 1970 */
  time: string | number | null;
  /** null if the line doesn't say, as in a log without them */
  level: Level | null;
  /** what it's about. Lines from before there were tags have none */
  tags: string[];
  cells: string[];
  /** the line itself */
  raw: string;
}

export interface Table {
  /** what the cells are, if the file says so */
  columns: string[] | null;
  lines: Line[];
}

/** What a file is, by its name. Those that are full have a number before their ending, the last one 1. */
const KINDS: [name: string, title: string][] = [
  ['service', 'What happened'],
  ['build', 'Builds'],
  ['telemetry', 'The keyboard, each second'],
  ['savetest', 'Save tests'],
];

export function kindOf(name: string): { title: string; order: number } {
  const [first = '', number] = name.split('.');
  const at = KINDS.findIndex(([kind]) => kind === first);
  const kind = at < 0 ? KINDS.length : at;
  return { title: KINDS[at]?.[1] ?? name, order: kind * 1000 + (Number(number) || 0) };
}

const shown = (value: unknown) => (typeof value === 'string' ? value : JSON.stringify(value));

/** Everything that a line says, for the one that the user looks at. */
export function details({ columns }: Table, { raw }: Line): [name: string, value: string][] {
  if (columns) return raw.split(',').map((value, i) => [columns[i] ?? '', value]);
  try {
    const all = Object.entries(JSON.parse(raw) as Record<string, unknown>);
    return all.filter(([, value]) => value !== null).map(([name, value]) => [name, name === 'tags' && Array.isArray(value) ? value.join(', ') : shown(value)]);
  } catch {
    return [['', raw]];
  }
}

function json(raw: string, nameOf: (board: string) => string): Line {
  try {
    const { time, level, tags: about, board, text, ...more } = JSON.parse(raw) as Record<string, unknown>;
    const rest = Object.entries(more).filter(([, value]) => value !== null).map(([name, value]) => `${name} ${shown(value)}`);
    const tags = Array.isArray(about) ? about.map(String) : [];
    const cells = [board ? nameOf(String(board)) : '', tags.join(' '), text === undefined ? '' : shown(text), rest.join(', ')];
    return { time: (time as string) ?? null, level: LEVELS.find((one) => one === level) ?? null, tags, cells, raw };
  } catch {
    // one that was cut off, by a computer without power for one
    return { time: null, level: null, tags: [], cells: ['', '', raw, ''], raw };
  }
}

/** Adds lines to what's there, or starts with them. `nameOf` is what a board is called. */
export function read(before: Table | null, text: string, nameOf: (board: string) => string): Table {
  const all = text.split('\n').filter(Boolean);
  const isJson = before ? !before.columns : text.startsWith('{');
  if (isJson) return { columns: null, lines: [...(before?.lines ?? []), ...all.map((raw) => json(raw, nameOf))] };
  const columns = before?.columns ?? all.shift()?.split(',') ?? [];
  const [time, board] = [columns.indexOf('time'), columns.indexOf('device')];
  const line = (raw: string): Line => {
    const cells = raw.split(',');
    const at = cells[time] ?? null;
    if (board >= 0) cells[board] = nameOf(cells[board] ?? '');
    return { time: at, level: null, tags: [], cells: cells.filter((_, i) => i !== time), raw };
  };
  return { columns, lines: [...(before?.lines ?? []), ...all.map(line)] };
}

/** How many letters each column needs: its name's, or the longest value's among the first and the last lines. */
export function widths({ columns, lines }: Table): number[] {
  const named = (columns ?? []).filter((name) => name !== 'time');
  const some = [...lines.slice(0, 200), ...lines.slice(-200)];
  return named.map((name, i) => Math.max(name.length, ...some.map(({ cells }) => cells[i]?.length ?? 0)));
}

/** What the user wants to see of a log. */
export interface Filter {
  levels: ReadonlySet<Level>;
  /** none is all of them */
  tags: ReadonlySet<string>;
}

export const FIRST_FILTER: Filter = { levels: new Set(['error', 'warning']), tags: new Set() };

/** Those that aren't there come in, the others go. */
export function toggled<T>(all: ReadonlySet<T>, one: T): Set<T> {
  const now = new Set(all);
  if (!now.delete(one)) now.add(one);
  return now;
}

/** The lines that are wanted. One that doesn't say its level is always there, unless it's about something else. */
export const filtered = (lines: Line[], { levels, tags }: Filter): Line[] =>
  lines.filter((line) => (!line.level || levels.has(line.level)) && (tags.size === 0 || line.tags.some((tag) => tags.has(tag))));

/** What the lines are about, by name. */
export const tagsOf = (lines: Line[]): string[] => [...new Set(lines.flatMap(({ tags }) => tags))].sort();

/** Which lines have this in them. */
export function find(lines: Line[], typed: string): number[] {
  const wanted = typed.trim().toLowerCase();
  if (!wanted) return [];
  return lines.flatMap(({ cells }, i) => (cells.some((cell) => cell.toLowerCase().includes(wanted)) ? [i] : []));
}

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
