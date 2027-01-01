// The pedals in 3D: both feet, what each pedal does, and the lights between them.

import * as T from 'three';

import file from '../../../../devices/arcpedals_mk2.glb?url';
import { Cap, type Slot } from './decal.ts';
import { type Frame, mirrored, turnFaces } from './frames.ts';
import { OFF } from './lights.ts';
import { type Moment, type Place, Scene, UNLIT, asColour, load, meshesOf, radians, scratch } from './scene.ts';

/** The middle between the feet to a foot's middle, in mm. */
const APART = 142;
/** How far they're tilted back, for a look under the hoods: 0 is from right above. */
const TILT = radians(54);
/** What's further towards the user than this may be off the picture, in mm. */
const HEELS = 15;
/** How wide their name is, in points. */
const NAME = 205;
const CAP = '#1a1a1b';
/** As in the photos: colour, roughness. */
const COATS: [RegExp, string, number][] = [
  [/_PEDAL_|^PEDAL_/, CAP, 0.6], [/_slot_/, '#2c2d30', 0.5], [/_tunnels$/, '#b9bdc1', 0.45], [/_hood_/, '#d2d3d2', 0.6],
  [/_body_(floor|arms)$|_letters$/, '#b4b5b4', 0.85], [/./, '#1e1e1f', 0.85],
];
const isSide = (part: string) => /_(LEFT|RIGHT)$/.test(part);
/** The left foot's mirrors the right one's, so left is right. */
const leftOf = (name: string) => name.replace('PEDAL_R_', 'PEDAL_L_').replace(/_(LEFT|RIGHT)$/, (_, way) => (way === 'LEFT' ? '_RIGHT' : '_LEFT'));

const pointsOf = (geometry: T.BufferGeometry) => {
  const place = geometry.getAttribute('position');
  return Array.from({ length: place.count }, (_, i) => new T.Vector3().fromBufferAttribute(place as T.BufferAttribute, i));
};
const span = (points: T.Vector3[], way: T.Vector3) => {
  const all = points.map((point) => point.dot(way));
  return [Math.min(...all), Math.max(...all)] as const;
};

/** Where a pedal's face is, from the slot in it, and where the slot is on that. */
function faceOf(pedal: T.BufferGeometry, slot: T.BufferGeometry): { frame: Frame; slot: Slot } {
  const flat = slot.index ? slot.toNonIndexed() : slot;
  const [a, b, c] = pointsOf(flat) as [T.Vector3, T.Vector3, T.Vector3];
  const out = b.clone().sub(a).cross(c.clone().sub(a)).normalize();
  const sides = [b.clone().sub(a), c.clone().sub(b)].sort((one, other) => other.length() - one.length());
  const right = sides[0]!.normalize();
  // a side's is read from where the foot is, and the others from above
  const up = out.clone().cross(right).normalize();
  const away = Math.abs(out.y) > 0.5 ? new T.Vector3(0, 0, -1) : new T.Vector3(0, 1, 0);
  if (up.dot(away) < 0) up.negate(), right.negate();
  const points = pointsOf(pedal);
  const top = a.dot(out) + 1.2;
  const face = points.filter((point) => point.dot(out) > top - 3);
  const [x, y] = [span(face, right), span(face, up)];
  const [sx, sy] = [span([a, b, c], right), span([a, b, c], up)];
  // what's put on it goes over its edge, which is a bit higher
  const size: [number, number] = [x[1] - x[0], y[1] - y[0]];
  const at = right.clone().multiplyScalar((x[0] + x[1]) / 2).addScaledVector(up, (y[0] + y[1]) / 2).addScaledVector(out, span(face, out)[1]);
  return {
    frame: { at, out, up, right, size },
    slot: { x: (sx[0] - x[0]) / size[0], y: (y[1] - sy[1]) / size[1], wide: (sx[1] - sx[0]) / size[0], high: (sy[1] - sy[0]) / size[1] },
  };
}

/** The middle of the rail over a side's, so far towards the heel. */
const onRail = ({ at, out }: Pick<Frame, 'at' | 'out'>, down: number) => new T.Vector3(at.x - Math.sign(out.x) * (out.x > 0 === at.x > 0 ? 26 : 16), 60, at.z + down);

class PedalsScene extends Scene {
  private readonly caps = new Map<string, Cap>();
  /** What a side's does, on the rail over it: its face can't be read from above. */
  private readonly labels = new Map<string, Cap>();

  constructor() {
    super(model);
  }

  protected canSeeThrough() {
    return true;
  }

  protected build(foot: T.Object3D) {
    const meshes = meshesOf(foot);
    const faces = new Map<string, ReturnType<typeof faceOf>>();
    for (const { name, geometry: raw } of meshes) {
      const geometry = raw.clone().translate(APART, 0, 0);
      if (name.startsWith('PEDAL_')) {
        const slot = meshes.find((one) => one.name === name.replace('PEDAL_R', 'slot'))!;
        faces.set(name, faceOf(geometry, slot.geometry.clone().translate(APART, 0, 0)));
      }
      for (const isLeft of [false, true]) {
        // the letters are on the right of both, and not in mirror writing
        const isLetters = name === 'letters';
        const own = !isLeft ? geometry : isLetters ? geometry.clone().translate(-2 * APART, 0, 0) : geometry.clone().scale(-1, 1, 1);
        if (isLeft && !isLetters) turnFaces(own);
        const part = name.startsWith('slot_') ? name.replace('slot', 'PEDAL_R') : name.startsWith('PEDAL_') ? name : null;
        const its = part && (isLeft ? leftOf(part) : part);
        const key = name.startsWith('PEDAL_') ? its! : name.startsWith('slot_') ? its!.replace('PEDAL_L', 'L_slot').replace('PEDAL_R', 'R_slot') : `${isLeft ? 'L' : 'R'}_${name}`;
        const [, colour, roughness] = COATS.find(([like]) => like.test(key))!;
        const mesh = new T.Mesh(own, new T.MeshStandardMaterial({ color: colour, roughness, metalness: 0 }));
        Object.assign(mesh.userData, { key, part: its });
        this.pieces.set(key, { mesh, base: new T.Color(colour), inside: null });
        this.scene.add(mesh);
      }
    }
    for (const [name, { frame, slot }] of faces) {
      const other = { frame: mirrored(frame), slot: { ...slot, x: 1 - slot.x - slot.wide } };
      for (const [part, its] of [[name, { frame, slot }], [leftOf(name), other]] as const) {
        this.frames.set(part, its.frame);
        const cap = new Cap(its.frame, part, its.slot);
        this.caps.set(part, cap);
        this.scene.add(cap.mesh);
        if (!isSide(part)) continue;
        // turned to where it's seen from
        const [out, up] = [new T.Vector3(0, Math.cos(TILT), Math.sin(TILT)), new T.Vector3(0, Math.sin(TILT), -Math.cos(TILT))];
        const label = new Cap({ at: onRail(its.frame, 0), out, up, right: new T.Vector3(1, 0, 0), size: [27, 15] }, part, { x: 0, y: 0, wide: 0, high: 0 });
        label.mesh.material.depthTest = false;
        this.labels.set(part, label);
        this.scene.add(label.mesh);
      }
    }
  }

  /** From above little can be seen of a side's, so what's over it counts as well. */
  override at(x: number, y: number): string | null {
    const part = super.at(x, y);
    const point = !part && this.hit(x, y)?.point;
    if (!point) return part;
    for (const [name, { at, size }] of this.frames) {
      if (isSide(name) && Math.abs(point.z - at.z) < size[0] / 2 && Math.sign(point.x) === Math.sign(at.x)) {
        const out = (point.x - at.x) * -Math.sign(this.frames.get(name)!.out.x);
        if (out > -1 && out < 48) return name;
      }
    }
    return null;
  }

  /** At a pedal's lower edge, or on the rail for a side's. */
  protected override spotOf(part: string) {
    const { at, up, out, size } = this.frames.get(part) ?? {};
    if (!at) return null;
    if (isSide(part)) return onRail({ at, out: out! }, 17);
    return at.clone().addScaledVector(up!, size![1] * -0.45);
  }

  protected placeOf(part: string | null): Place {
    const frame = part && this.frames.get(part);
    // the end with the pedals: the heels are off the picture until it's turned or zoomed, or there's room. Their name goes
    // next to them, or over them where they're too wide for that
    if (!frame) {
      const fit = (above: number) => this.placeFor(new T.Vector3(0, Math.cos(TILT), Math.sin(TILT)), (_, point) => point.z < HEELS, above);
      const { target, way, far } = fit(0);
      const corner = new T.Vector3(-APART - 122, 70, -187).sub(target);
      const across = corner.x / (far - corner.dot(way)) / Math.tan(radians(this.camera.fov) / 2);
      const left = (this.canvas.clientWidth + across * this.canvas.clientHeight) / 2;
      return fit(left < NAME ? 26 : 0);
    }
    const { at, out, up, right, size } = frame;
    const long = Math.max(...size);
    const [down, across] = isSide(part) ? [-0.8, 0.15] : [0.55, 0.12];
    const way = out.clone().addScaledVector(up, -down).addScaledVector(right, (at.x < 0 ? -1 : 1) * across).normalize();
    return { target: at.clone().addScaledVector(out, -3), way, far: this.farFor(long * 1.9, long * 1.9) + long / 2, up: up.clone() };
  }

  protected paint(now: Moment) {
    const { part: open, looks, legends = 'printed', tunnels = OFF } = this.view;
    for (const [key, piece] of this.pieces) {
      const { material, userData } = piece.mesh;
      material.color.copy(piece.base);
      material.emissive.set('#000000');
      const isTunnel = key.endsWith('_tunnels');
      if (isTunnel || key.includes('_slot_')) {
        asColour(scratch, isTunnel ? this.light('tunnels', now.time, tunnels) : this.light(userData.part as string, now.time));
        material.color.lerp(scratch, 0.7 * Math.max(scratch.r, scratch.g, scratch.b));
        material.emissive.copy(scratch);
        material.emissiveIntensity = isTunnel ? 0.8 : 1;
      }
      this.finish(key, piece, true, now);
    }
    for (const [part, cap] of this.caps) {
      const { opacity } = this.pieces.get(part)!.mesh.material;
      cap.mesh.visible = opacity > 0.02;
      const { text, isBelow } = looks[part] ?? UNLIT;
      cap.show(this.light(part, now.time), legends === 'assigned' ? text : null, CAP, !!isBelow, opacity);
    }
    for (const [name, label] of this.labels) {
      const { text, isBelow } = looks[name] ?? UNLIT;
      label.mesh.visible = legends === 'assigned' && !open && !!text;
      label.show([0, 0, 0], text, CAP, !!isBelow, 1);
    }
  }
}

const model = load(file);
let one: PedalsScene | null = null;
export const thePedals = (): Scene => (one ??= new PedalsScene());
