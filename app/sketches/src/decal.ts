// What's on a cap or on the screen: a picture on something see-through, just over it.

import * as T from 'three';

import { LEGENDS } from './data.ts';
import type { Frame } from './frames.ts';
import { type Rgb, css } from './lights.ts';
import { Screen, type Shown } from './screen.ts';

const PX = 256;

export class Decal {
  readonly mesh: T.Mesh<T.PlaneGeometry, T.MeshBasicMaterial>;
  private readonly canvas = document.createElement('canvas');
  private readonly texture: T.CanvasTexture;
  private readonly part: string;
  private last = '';
  private own: Screen | null = null;

  constructor(frame: Frame, lift: number, part: string) {
    const [wide, high] = frame.size;
    this.part = part;
    this.canvas.width = part.endsWith('_LCD') ? PX * 2 : PX;
    this.canvas.height = Math.round((this.canvas.width * high) / wide);
    this.texture = new T.CanvasTexture(this.canvas);
    this.texture.colorSpace = T.SRGBColorSpace;
    this.texture.anisotropy = 8;
    const material = new T.MeshBasicMaterial({ map: this.texture, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -4, toneMapped: false });
    this.mesh = new T.Mesh(new T.PlaneGeometry(wide, high), material);
    this.mesh.position.copy(frame.at).addScaledVector(frame.out, lift);
    this.mesh.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(frame.right, frame.up, frame.out));
    this.mesh.userData.part = part.endsWith('_LCD') ? null : part;
    this.mesh.userData.key = part.endsWith('_LCD') ? null : part;
  }

  private draw(key: string, make: (pen: CanvasRenderingContext2D, w: number, h: number) => void) {
    if (key === this.last) return;
    this.last = key;
    const pen = this.canvas.getContext('2d')!;
    pen.clearRect(0, 0, this.canvas.width, this.canvas.height);
    make(pen, this.canvas.width, this.canvas.height);
    this.texture.needsUpdate = true;
  }

  /** The legend that's on the real cap, with its led shining through. With `text`, what the key does is under it, faint if that's the layer below's. */
  cap(led: Rgb, text: string | null, cap: string, isBelow = false) {
    this.draw(`${css(led)} ${text} ${cap} ${isBelow}`, (pen, w, h) => {
      const legend = LEGENDS[this.part] ?? '▬';
      const lit = Math.max(...led);
      // the plastic of a legend is grey while nothing's behind it
      const colour = css(led.map((one) => 0.45 * (1 - lit) + one) as Rgb);
      pen.fillStyle = pen.strokeStyle = colour;
      pen.shadowColor = css(led);
      pen.shadowBlur = 20 * lit;
      const isThumb = this.part.includes('THUMB');
      if (legend === '▬') {
        const top = w * (isThumb ? 0.2 : 0.1);
        pen.fillRect(w * 0.23, top, w * 0.54, w * 0.14);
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
      pen.shadowBlur = 0;
      if (legend === 'F' || legend === 'J') {
        pen.fillStyle = 'rgb(140 140 140 / 45%)';
        pen.fillRect(w * 0.36, h * 0.88, w * 0.28, 5);
      }
      if (!text) return;
      let size = text.length === 1 ? 88 : 62;
      const font = () => (pen.font = `600 ${size}px system-ui, sans-serif`);
      font();
      while (pen.measureText(text).width > w - 24 && size > 20) (size -= 4), font();
      const [r, g, b] = [1, 3, 5].map((at) => parseInt(cap.slice(at, at + 2), 16)) as Rgb;
      pen.fillStyle = 0.3 * r + 0.59 * g + 0.11 * b > 140 ? '#17181a' : '#ffffff';
      pen.textAlign = 'center';
      pen.textBaseline = 'middle';
      pen.globalAlpha = isBelow ? 0.4 : 1;
      pen.fillText(text, w / 2, h * (isThumb ? 0.62 : 0.68));
      pen.globalAlpha = 1;
    });
  }

  /** The keyboard's own screen, or null while it's off. Whether it has changed. */
  screen(shown: Shown | null, time: number, isStill: boolean): boolean {
    this.own ??= new Screen(this.canvas.getContext('2d')!, this.part.startsWith('R'));
    const isNew = this.own.draw(shown, time, isStill);
    if (isNew) this.texture.needsUpdate = true;
    return isNew;
  }
}
