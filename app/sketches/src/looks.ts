// How the made-up parts are lit, for the app's model.

import { type Glow, type Rgb, mix, rgb } from '../../ui/src/model/lights.ts';
import type { Shown } from '../../ui/src/model/scene.ts';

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

export const BELOW = '#e6ebff';
export const OFF = '#000000';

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


const glowOf = (look: Look): Glow => ({
  key: [look.led, look.animation, look.period, look.depth, look.second].join(), moves: moves(look), at: (ms) => plain(look, ms),
});
export const shownAs = (looks: Record<string, Look>): Record<string, Shown> =>
  Object.fromEntries(Object.entries(looks).map(([part, look]) => [part, { text: look.text, glow: glowOf(look), ...(look.isBelow && { isBelow: true }) }]));
