// What a led looks like at a moment: whatever it does by itself, and a fade whenever it's told to be another way.

export type Rgb = [number, number, number];
export interface Glow {
  /** the same for the same look */
  key: string;
  /** whether it changes by itself */
  moves: boolean;
  at(ms: number): Rgb;
}

const FADE = 450;

export const rgb = (hex: string): Rgb => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255) as Rgb;
export const css = (colour: Rgb) => `rgb(${colour.map((one) => Math.round(one * 255)).join(' ')})`;
export const mix = (a: Rgb, b: Rgb, part: number) => a.map((one, i) => one + (b[i]! - one) * part) as Rgb;

/** One colour, or off. */
export function still(hex: string | null): Glow {
  const colour: Rgb = hex ? rgb(hex) : [0, 0, 0];
  return { key: hex ?? 'off', moves: false, at: () => colour };
}
export const OFF = still(null);

/** One led. */
export class Light {
  private key = '';
  private from: Rgb = [0, 0, 0];
  private since = -Infinity;
  now: Rgb = [0, 0, 0];

  /** Whether it's fading, which takes more pictures than what it does by itself. */
  show(glow: Glow, ms: number): boolean {
    if (glow.key !== this.key) {
      this.from = this.now;
      this.since = this.key ? ms : -Infinity;
      this.key = glow.key;
    }
    const part = Math.min(1, (ms - this.since) / FADE);
    this.now = mix(this.from, glow.at(ms), part * part * (3 - 2 * part));
    return part < 1;
  }
}
