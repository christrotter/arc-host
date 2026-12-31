// What a led looks like at a moment: its animation, and a fade whenever it's told to be another way.

export interface Look {
  /** what the part does */
  text: string;
  /** null is what the layer below has */
  led: string | null;
  animation?: string;
  /** in ms */
  period?: number;
  /** 0 to 100 */
  depth?: number;
  second?: string;
  /** the layer below's, as this one leaves it alone */
  isBelow?: boolean;
}
export type Rgb = [number, number, number];

export const BELOW = '#e6ebff';
export const OFF = '#000000';
const FADE = 450;

export const rgb = (hex: string): Rgb => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255) as Rgb;
export const css = (colour: Rgb) => `rgb(${colour.map((one) => Math.round(one * 255)).join(' ')})`;
const mix = (a: Rgb, b: Rgb, part: number) => a.map((one, i) => one + (b[i]! - one) * part) as Rgb;

export const moves = ({ animation }: Look) => !!animation && animation !== 'None';

/** Something like music, for as long as nothing listens. */
const loudness = (ms: number) => Math.min(1, Math.max(0, 0.45 + 0.3 * Math.sin(ms / 171) + 0.25 * Math.sin(ms / 67 + 1) + 0.2 * Math.sin(ms / 431)));

function plain(look: Look, ms: number): Rgb {
  const own = rgb(look.led ?? BELOW);
  if (!moves(look)) return own;
  const depth = (look.depth ?? 80) / 100;
  const at = (ms % (look.period ?? 2000)) / (look.period ?? 2000);
  const wave = 0.5 - 0.5 * Math.cos(at * 2 * Math.PI);
  switch (look.animation) {
    case 'Breathe': return mix(own, [0, 0, 0], wave * depth);
    case 'Blink': return mix(own, [0, 0, 0], at < 0.5 ? 0 : depth);
    case 'Two colours': return mix(own, rgb(look.second ?? '#7a00ff'), wave * depth);
    default: return mix(mix(own, [0, 0, 0], depth), own, loudness(ms));
  }
}

/** One led. */
export class Light {
  private key = '';
  private from: Rgb = [0, 0, 0];
  private since = -Infinity;
  now: Rgb = [0, 0, 0];

  /** Whether it goes on changing by itself. */
  show(look: Look, ms: number): boolean {
    const key = [look.led, look.animation, look.period, look.depth, look.second].join();
    if (key !== this.key) {
      this.from = this.now;
      this.since = this.key ? ms : -Infinity;
      this.key = key;
    }
    const part = Math.min(1, (ms - this.since) / FADE);
    this.now = mix(this.from, plain(look, ms), part * part * (3 - 2 * part));
    return part < 1 || moves(look);
  }
}
