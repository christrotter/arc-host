// What's on a cap or on the screen: a picture on something see-through, just over it.

import * as T from 'three';

import type { Frame } from './frames.ts';
import { type Rgb, rgb } from './lights.ts';
import { Screen, type ScreenShows } from './screen.ts';

const PX = 256;

/** What's on the real caps, as in the user's photos. ▬ is a cap with only a bar. */
const PRINTED = { L: ['~1▬▬▬▬', '▬QWERT', '▬ASDFG', '▬ZXCVB'], R: [['▬', '▬', '▬', '▬', '9', '▬'], ['Y', 'U', 'I', 'O', 'P', '▬'], ['H', 'J', 'K', 'L', '▬', ':;'], ['N', 'M', '<,', '>.', '?/', '▬']] };
export const LEGENDS: Record<string, string> = Object.fromEntries(
  (['L', 'R'] as const).flatMap((side) => PRINTED[side].flatMap((row, r) => [...row].map((legend, c) => [`${side}_R${r + 1}_C${c + 1}`, legend]))),
);


/** A sheet that lies on a frame. */
function sheet<M extends T.Material>(frame: Frame, lift: number, material: M): T.Mesh<T.PlaneGeometry, M> {
  Object.assign(material, { transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -4 });
  const mesh = new T.Mesh(new T.PlaneGeometry(...frame.size), material);
  mesh.position.copy(frame.at).addScaledVector(frame.out, lift);
  mesh.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(frame.right, frame.up, frame.out));
  return mesh;
}

const canvasFor = ([wide, high]: [number, number], width: number) => {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = Math.round((width * high) / wide);
  return canvas;
};

/** The picture says where the legend (red), its glow (green) and what the key does (blue) are, and this what colour those have. So
 * a led that changes takes no new picture. */
const PAINT = `
  uniform sampler2D map;
  uniform vec3 led;
  uniform vec4 ink;
  uniform float opacity;
  varying vec2 at;
  void main() {
    vec4 where = texture2D(map, at);
    float lit = max(led.r, max(led.g, led.b));
    vec4 all = vec4(led, 1.0) * where.g * lit;
    all = mix(all, vec4(min(vec3(1.0), 0.45 * (1.0 - lit) + led), 1.0), where.r);
    all = mix(all, vec4(ink.rgb, 1.0), where.b * ink.a);
    gl_FragColor = all * opacity;
  }`;
const PLACE = 'varying vec2 at; void main() { at = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }';

/** Where a pedal's led shines through, as shares of its face from the upper left. */
export interface Slot {
  x: number;
  y: number;
  wide: number;
  high: number;
}

export class Cap {
  readonly mesh: T.Mesh<T.PlaneGeometry, T.ShaderMaterial>;
  private readonly canvas: HTMLCanvasElement;
  private readonly texture: T.CanvasTexture;
  private readonly part: string;
  private readonly slot: Slot | undefined;
  /** undefined before anything's on it */
  private last: string | null | undefined;

  constructor(frame: Frame, part: string, slot?: Slot) {
    this.part = part;
    this.slot = slot;
    this.canvas = canvasFor(frame.size, PX);
    this.texture = new T.CanvasTexture(this.canvas);
    this.texture.anisotropy = 8;
    this.mesh = sheet(frame, 0.15, new T.ShaderMaterial({
      uniforms: { map: { value: this.texture }, led: { value: new T.Vector3() }, ink: { value: new T.Vector4() }, opacity: { value: 1 } },
      vertexShader: PLACE, fragmentShader: PAINT, premultipliedAlpha: true, toneMapped: false,
    }));
    Object.assign(this.mesh.userData, { part, key: part });
  }

  /** The legend that's on the real cap, with its led shining through. With `text`, what the key does is under it, faint if that's the layer below's. */
  show(led: Rgb, text: string | null, cap: string, isBelow: boolean, opacity: number) {
    const { uniforms } = this.mesh.material;
    uniforms.led!.value.set(...led);
    uniforms.opacity!.value = opacity;
    const [r, g, b] = rgb(cap);
    const ink: Rgb = 0.3 * r + 0.59 * g + 0.11 * b > 0.55 ? [0.09, 0.094, 0.1] : [1, 1, 1];
    uniforms.ink!.value.set(...ink, isBelow ? 0.4 : 1);
    if (text === this.last) return;
    this.last = text;
    this.draw(text);
    this.texture.needsUpdate = true;
  }

  private draw(text: string | null) {
    const pen = this.canvas.getContext('2d')!;
    const { width: w, height: h } = this.canvas;
    pen.globalCompositeOperation = 'source-over';
    pen.fillStyle = '#000000';
    pen.fillRect(0, 0, w, h);
    pen.globalCompositeOperation = 'lighter';
    // the glow alone: what casts it is off the picture
    pen.save();
    pen.shadowColor = '#00ff00';
    pen.shadowBlur = 20;
    pen.shadowOffsetX = 2 * w;
    pen.translate(-2 * w, 0);
    this.legend(pen, w, '#00ff00');
    pen.restore();
    // a pedal's slot is in its shape
    if (!this.slot) this.legend(pen, w, '#ff0000');
    const own = LEGENDS[this.part];
    if (own === 'F' || own === 'J') {
      pen.fillStyle = '#500000';
      pen.fillRect(w * 0.36, h * 0.88, w * 0.28, 5);
    }
    if (!text) return;
    const room = this.slot ? h * (0.96 - this.slot.y - this.slot.high) : 0;
    let size = this.slot ? Math.min(this.slot.wide ? 64 : 96, room * 0.8) : text.length === 1 ? 88 : 62;
    const font = () => (pen.font = `600 ${size}px system-ui, sans-serif`);
    font();
    while (pen.measureText(text).width > w - 24 && size > 20) (size -= 4), font();
    pen.fillStyle = '#0000ff';
    pen.textAlign = 'center';
    pen.textBaseline = 'middle';
    pen.fillText(text, w / 2, h * (this.slot ? (1.04 + this.slot.y + this.slot.high) / 2 : this.part.includes('THUMB') ? 0.62 : 0.68), w - 8);
  }

  private legend(pen: CanvasRenderingContext2D, w: number, colour: string) {
    const legend = LEGENDS[this.part] ?? '▬';
    pen.fillStyle = pen.strokeStyle = colour;
    if (this.slot) {
      const { height: h } = this.canvas;
      pen.fillRect(w * this.slot.x, h * this.slot.y, w * this.slot.wide, h * this.slot.high);
    } else if (legend === '▬') {
      pen.fillRect(w * 0.23, w * (this.part.includes('THUMB') ? 0.2 : 0.1), w * 0.54, w * 0.14);
    } else if (legend === '~') {
      pen.lineWidth = w * 0.11;
      pen.beginPath();
      pen.moveTo(w * 0.24, w * 0.2);
      pen.bezierCurveTo(w * 0.4, w * 0.02, w * 0.58, w * 0.36, w * 0.76, w * 0.17);
      pen.stroke();
    } else {
      pen.textAlign = 'center';
      pen.textBaseline = 'alphabetic';
      const isPair = legend.length > 1;
      pen.font = `700 ${w * (isPair ? 0.32 : 0.4)}px 'Source Sans 3', 'Helvetica Neue', system-ui, sans-serif`;
      pen.fillText(legend, w / 2, w * (isPair ? 0.32 : 0.37));
    }
  }
}

/** The keyboard's own screen. */
export class Glass {
  readonly mesh: T.Mesh<T.PlaneGeometry, T.MeshBasicMaterial>;
  private readonly texture: T.CanvasTexture;
  private readonly own: Screen;

  constructor(frame: Frame, hasCable: boolean) {
    const canvas = canvasFor(frame.size, PX * 2);
    this.texture = new T.CanvasTexture(canvas);
    this.texture.colorSpace = T.SRGBColorSpace;
    this.texture.anisotropy = 8;
    this.own = new Screen(canvas.getContext('2d')!, hasCable);
    this.mesh = sheet(frame, 0.15, new T.MeshBasicMaterial({ map: this.texture, toneMapped: false }));
  }

  /** Null while it's off. */
  show(shown: ScreenShows | null, time: number, isStill: boolean, opacity: number) {
    this.mesh.material.opacity = opacity;
    if (this.own.draw(shown, time, isStill)) this.texture.needsUpdate = true;
  }
}
