import type { Measure } from './legend.ts';

/** How a font's text is measured, all for a font of size 1. */
export interface Font {
  measure: Measure;
  /** a line's height, and how far down in it the letters stand */
  tall: number;
  down: number;
}

const SIZE = 100;
const fonts = new Map<string, Font>();

/** What's measured from now on may be another font under the same name. */
export const forgetFonts = () => fonts.clear();

/** `font` is what CSS has in `font`, without the size: a weight and families. */
export function fontOf(weight: string, families: string): Font {
  const name = `${weight} ${SIZE}px ${families}`;
  let font = fonts.get(name);
  if (!font) {
    const pen = document.createElement('canvas').getContext('2d')!;
    pen.font = name;
    const widths = new Map<string, number>();
    const { fontBoundingBoxAscent: up, fontBoundingBoxDescent: below } = pen.measureText('x');
    font = {
      measure(text) {
        let width = widths.get(text);
        if (width === undefined) {
          pen.font = name;
          width = pen.measureText(text).width / SIZE;
          widths.set(text, width);
        }
        return width;
      },
      tall: (up + below) / SIZE,
      down: up / SIZE,
    };
    fonts.set(name, font);
  }
  return font;
}
