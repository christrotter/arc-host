// Fits a legend in its place: wrapped at its spaces, smaller if it has to be, and in the end cut in the middle of a word.

/** How wide a text is in a font of size 1. */
export type Measure = (text: string) => number;

export interface Legend {
  lines: string[];
  size: number;
}

/** The smallest that a legend gets, next to what it wants to be. */
const LEAST = 0.5;
const SMALLER = 0.9;

export function fit(
  text: string,
  { width, height, size, tall }: { width: number; height: number; size: number; /** a line, in a font of size 1 */ tall: number },
  measure: Measure,
): Legend {
  for (const isCut of [false, true]) {
    for (let now = size; now > size * LEAST; now *= SMALLER) {
      const lines = wrapped(text, width / now, measure, isCut);
      if (lines && lines.length * now * tall <= height) return { lines, size: now };
    }
  }
  // as much of it as there's room for
  const least = size * LEAST;
  const lines = wrapped(text, width / least, measure, true) ?? [text];
  const room = Math.max(1, Math.floor(height / (least * tall)));
  if (lines.length > room) {
    lines.length = room;
    lines[room - 1] = `${lines[room - 1]!.slice(0, -1)}…`;
  }
  return { lines, size: least };
}

/** Null if a word is too wide and may not be cut. */
function wrapped(text: string, width: number, measure: Measure, isCut: boolean): string[] | null {
  const lines: string[] = [];
  let line = '';
  for (let word of text.split(' ')) {
    if (measure(word) > width) {
      if (!isCut) return null;
      while (word.length > 1 && measure(word) > width) {
        let long = word.length - 1;
        while (long > 1 && measure(word.slice(0, long)) > width) long--;
        if (line) lines.push(line);
        line = '';
        lines.push(word.slice(0, long));
        word = word.slice(long);
      }
    }
    const longer = line ? `${line} ${word}` : word;
    if (measure(longer) <= width) {
      line = longer;
    } else {
      lines.push(line);
      line = word;
    }
  }
  if (line) lines.push(line);
  return lines;
}
