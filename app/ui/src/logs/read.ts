// A log's lines, whichever way the file has them: JSON on each line, or columns with a first line that names them.

export interface Line {
  /** when it was, as the file says it: a date, or seconds since 1970 */
  time: string | number | null;
  isWarning: boolean;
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
    return all.filter(([, value]) => value !== null).map(([name, value]) => [name, shown(value)]);
  } catch {
    return [['', raw]];
  }
}

function json(raw: string, nameOf: (board: string) => string): Line {
  try {
    const { time, level, board, text, ...more } = JSON.parse(raw) as Record<string, unknown>;
    const rest = Object.entries(more).filter(([, value]) => value !== null).map(([name, value]) => `${name} ${shown(value)}`);
    const cells = [board ? nameOf(String(board)) : '', text === undefined ? '' : shown(text), rest.join(', ')];
    return { time: (time as string) ?? null, isWarning: level === 'warning', cells, raw };
  } catch {
    // one that was cut off, by a computer without power for one
    return { time: null, isWarning: false, cells: ['', raw, ''], raw };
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
    return { time: at, isWarning: false, cells: cells.filter((_, i) => i !== time), raw };
  };
  return { columns, lines: [...(before?.lines ?? []), ...all.map(line)] };
}

/** How many letters each column needs: its name's, or the longest value's among the first and the last lines. */
export function widths({ columns, lines }: Table): number[] {
  const named = (columns ?? []).filter((name) => name !== 'time');
  const some = [...lines.slice(0, 200), ...lines.slice(-200)];
  return named.map((name, i) => Math.max(name.length, ...some.map(({ cells }) => cells[i]?.length ?? 0)));
}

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
