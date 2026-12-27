import type { Measure } from './legend.ts';

/** How the legends' text is measured, all for a font of size 1. */
export interface Font {
  measure: Measure;
  /** a line's height, and how far down in it the letters stand */
  tall: number;
  down: number;
}

const SIZE = 100;
/** The most room that a line gets: legends are short, and some fonts keep far more free above and below their letters. */
const TALLEST = 1.3;
let font: Font | null = null;

/** The font that the legends are in, as `board.css` has it. */
export function boardFont(): Font {
  if (font) return font;
  const pen = document.createElement('canvas').getContext('2d')!;
  pen.font = `500 ${SIZE}px system-ui, sans-serif`;
  const widths = new Map<string, number>();
  const { fontBoundingBoxAscent: up, fontBoundingBoxDescent: below } = pen.measureText('x');
  const spare = Math.max(0, up + below - TALLEST * SIZE);
  font = {
    measure(text) {
      let width = widths.get(text);
      if (width === undefined) {
        width = pen.measureText(text).width / SIZE;
        widths.set(text, width);
      }
      return width;
    },
    tall: (up + below - spare) / SIZE,
    down: (up - spare / 2) / SIZE,
  };
  return font;
}
