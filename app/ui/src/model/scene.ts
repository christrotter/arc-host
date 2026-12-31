// The keyboard in 3D, from its CAD file: both halves, the caps' legends and leds, and a camera that flies to a part. There's one of
// it for the whole window: whatever shows it last has it, so opening an editor goes on from where the camera was.

import * as T from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { toCreasedNormals } from 'three/addons/utils/BufferGeometryUtils.js';

import file from '../../../../devices/arcboard_mk22.glb?url';
import { FINISHES, coatOf, painted } from './coats.ts';
import { Cap, Glass } from './decal.ts';
import { Hand } from './hand.ts';
import { type Frame, axisOf, mirrored, topOf, turnFaces } from './frames.ts';
import { type Glow, Light, OFF, type Rgb, still } from './lights.ts';

/** What's said of a part. */
export interface Shown {
  /** what it does */
  text: string;
  glow: Glow;
  /** what it does is the layer below's */
  isBelow?: boolean;
}
export type Turn = 'left' | 'right' | null;
export interface View {
  /** what the camera looks at, or null for all of it */
  part: string | null;
  /** what the parts do and how they're lit */
  looks: Record<string, Shown>;
  /** the layer's name on the screens, and the colours of the fins from front to back */
  screen?: string;
  /** scans in a second, for the screen on the half with the cable */
  scans?: number | undefined;
  fins?: (Glow | null)[];
  /** what's on the real caps, or what their keys do */
  legends?: 'printed' | 'assigned';
  /** which way an encoder turns right now */
  turn?: Turn;
  /** how fast a trackball rolls, 0 to 1 */
  roll?: number;
  background?: string | null;
  isDark?: boolean;
  hasPalm?: boolean;
  /** it can be turned with a drag, and the wheel brings it closer */
  isLoose?: boolean;
  /** pieces that light up for a moment when they're chosen: any longer and their colour couldn't be seen */
  marked?: string[];
}

/** The keyboard's middle to the inner edge of a half, in mm. */
const GAP = 6;
const FLIGHT = 950;
/** The least between straight up and where it's seen from, in radians. */
const TOP = 0.25;
/** What only moves by itself is drawn this often, in ms: leds as often as the keyboard's own, and the screens' sparkle. */
const TICK = 50;
const UNLIT: Shown = { text: '', glow: OFF };
const WHITE = still('#ffffff');
/** The outer edge of the shell: what's further out from above is the wing with its led panel. */
const WING = 128;
/** What isn't printed has a colour of its own: colour, roughness, metalness. */
const OTHERS: [RegExp, string, number, number][] = [
  // clear, whatever the rest is printed in: only their leds colour them
  [/_fins_\d$|_PANEL_/, '#e6e7ec', 0.45, 0],
  [/lcd$/, '#050506', 0.15, 0], [/_(gear|ringbody)$/, '#4a4d54', 0.6, 0], [/_hub$/, '#d5d6d2', 0.5, 0], [/_(axle|bearing)$/, '#c4c8ce', 0.25, 0.9],
  [/_pcb$/, '#14532f', 0.5, 0], [/_encoder$/, '#9aa0a8', 0.35, 0.7], [/_leds$/, '#ffffff', 0.4, 0], [/DPAD_/, '#8b8d90', 0.6, 0], [/./, '#444444', 0.7, 0],
];
const PALM = /^body_(palm|rest|tray)$/;
const isWheel = (part: string) => /_(RING|TOP_UPPER|TOP_LOWER)$/.test(part);
const isCap = (part: string) => /_R\d_C\d$|_THUMB_\d$/.test(part);

/** The left half mirrors the right one, so its columns and paddles count the other way, and left is right. */
const leftOf = (name: string) =>
  name.replace(/^R_/, 'L_').replace(/_C(\d)$/, (_, n) => `_C${7 - n}`).replace(/PADDLE_(\d)$/, (_, n) => `PADDLE_${4 - n}`)
    .replace(/DPAD_(LEFT|RIGHT)$/, (_, way) => `DPAD_${way === 'LEFT' ? 'RIGHT' : 'LEFT'}`);

interface Piece {
  mesh: T.Mesh<T.BufferGeometry, T.MeshStandardMaterial>;
  /** without a light on it, on its way to the paint's */
  base: T.Color;
  /** what's inside an encoder is only there for that one */
  inside: string | null;
  isPalm: boolean;
}
/** The led tray is under the wing's top. It shows through that while it's pointed at, as the panel can't be seen from above. */
interface Tray {
  mesh: T.Mesh<T.BufferGeometry, T.MeshBasicMaterial>;
  part: string;
}
interface Place {
  target: T.Vector3;
  way: T.Vector3;
  far: number;
  up: T.Vector3;
}
export interface Holder {
  box: HTMLElement;
  view: View;
}

const loaded = new GLTFLoader().loadAsync(file).then(({ scene }) => {
  scene.traverse((one) => void (one instanceof T.Mesh && (one.geometry = toCreasedNormals(one.geometry, 0.62))));
  return scene;
});
const scratch = new T.Color();
const asColour = (to: T.Color, [r, g, b]: Rgb) => to.setRGB(r, g, b, T.SRGBColorSpace);

export class Scene {
  readonly canvas = document.createElement('canvas');
  /** how many pictures it has drawn: none while nothing moves */
  drawn = 0;
  private readonly renderer = new T.WebGLRenderer({ canvas: this.canvas, antialias: true, alpha: true });
  private readonly scene = new T.Scene();
  private readonly camera = new T.PerspectiveCamera(28, 1, 1, 4000);
  private readonly pieces = new Map<string, Piece>();
  private readonly frames = new Map<string, Frame>();
  private readonly wheels = new Map<string, { group: T.Group; axis: T.Vector3; arrows: Record<'left' | 'right', T.Mesh<T.BufferGeometry, T.MeshBasicMaterial>> }>();
  private readonly caps = new Map<string, Cap>();
  private readonly screens = new Map<string, Glass>();
  private readonly lights = new Map<string, Light>();
  private readonly trays: Tray[] = [];
  /** The wing's face looks down and away from the sun, so it's lit from where it's seen. */
  private readonly lamp = new T.DirectionalLight('#ffffff', 0);
  private readonly holders: Holder[] = [];
  private view: View = { part: null, looks: {} };
  private from: Place | null = null;
  private to: Place | null = null;
  private now: Place | null = null;
  private started = -Infinity;
  private spin = { x: 0, y: 0, near: 1 };
  private readonly hand = new Hand();
  private through = new Set<string>();
  private isReady = false;
  private frame = 0;
  private ticks = 0;
  private last = 0;
  /** what's laid over the picture and has to stay on its parts */
  private readonly followers = new Set<() => void>();
  private hovered: string | null = null;
  private flashed = -Infinity;
  private pointed = -Infinity;

  constructor() {
    this.canvas.className = 'picture';
    this.renderer.setPixelRatio(Math.min(2, devicePixelRatio));
    // made for things whose colours have to be right
    this.renderer.toneMapping = T.NeutralToneMapping;
    this.scene.environment = new T.PMREMGenerator(this.renderer).fromScene(new RoomEnvironment(), 0.04).texture;
    this.scene.environmentIntensity = 0.55;
    const sun = new T.DirectionalLight('#ffffff', 1.7);
    sun.position.set(-160, 320, -60);
    this.scene.add(new T.HemisphereLight('#ffffff', '#6a6d72', 0.7), sun, this.lamp, this.lamp.target);
    new ResizeObserver(() => {
      this.aim();
      this.wake();
    }).observe(this.canvas);
    painted.subscribe(() => this.wake());
    void loaded.then((scene) => {
      this.build(scene);
      this.isReady = true;
      this.canvas.dataset.ready = 'true';
      this.aim();
      this.wake();
    });
  }

  // ---- who shows it

  enter(holder: Holder) {
    // the first one starts with all of the keyboard, and goes to its part from there
    if (!this.holders.length) this.now = null;
    this.holders.push(holder);
    this.give();
  }

  leave(holder: Holder) {
    this.holders.splice(this.holders.indexOf(holder), 1);
    this.give();
  }

  changed(holder: Holder) {
    if (holder === this.holders.at(-1)) this.show(holder.view);
  }

  private give() {
    const top = this.holders.at(-1);
    if (!top) return void this.canvas.remove();
    if (this.canvas.parentElement !== top.box) top.box.prepend(this.canvas);
    this.show(top.view);
  }

  private show(view: View) {
    const isOther = Scene.key(view.part) !== Scene.key(this.view.part) || !this.now;
    if (view.marked && view.marked.join() !== this.view.marked?.join()) this.flashed = performance.now();
    this.view = view;
    if (isOther) {
      this.spin = { x: 0, y: 0, near: 1 };
      this.hand.reset();
      this.from = this.now;
      this.started = performance.now();
      this.aim();
    }
    this.wake();
  }

  // ---- what's in it

  private build(half: T.Object3D) {
    const meshes: T.Mesh[] = [];
    half.traverse((one) => void (one instanceof T.Mesh && meshes.push(one)));
    const fins = meshes.findIndex(({ name }) => name === 'body_fins');
    meshes.splice(fins, 1, ...apart(meshes[fins]!));
    // a panel is the same on both halves, turned round, or the left logo would be in mirror writing
    const turned = new T.Box3().setFromObject(half.getObjectByName('body_insert')!);
    const round = turned.min.z + turned.max.z;
    const shift = GAP - new T.Box3().setFromObject(half.getObjectByName('body_bottom')!).min.x;
    for (const { name, geometry: raw } of meshes) {
      const geometry = raw.clone().translate(shift, 0, 0);
      for (const isLeft of [false, true]) {
        const side = isLeft ? 'L' : 'R';
        const key = name.startsWith('R_') ? (isLeft ? leftOf(name) : name) : `${side}_${name}`;
        const isPanel = /PANEL|insert|ledtray/.test(name);
        const own = isLeft ? geometry.clone().applyMatrix4(new T.Matrix4().makeScale(-1, 1, isPanel ? -1 : 1).setPosition(0, 0, isPanel ? round : 0)) : geometry;
        if (isLeft && !isPanel) turnFaces(own);
        if (name === 'body_ledtray') {
          const mesh = new T.Mesh(own, new T.MeshBasicMaterial({ transparent: true, opacity: 0, depthTest: false, depthWrite: false, toneMapped: false }));
          mesh.renderOrder = 5;
          this.scene.add(mesh);
          this.trays.push({ mesh, part: `${side}_PANEL` });
          continue;
        }
        const [, colour, roughness, metalness] = OTHERS.find(([like]) => like.test(key))!;
        const mesh = new T.Mesh(own, new T.MeshStandardMaterial({ color: colour, roughness, metalness }));
        const inside = /^in_(RING|TOP_UPPER|TOP_LOWER)_/.exec(name)?.[1];
        Object.assign(mesh.userData, { key, part: isPanel ? `${side}_PANEL` : name.startsWith('R_') || name === 'ball' ? key : name.startsWith('dpad') ? `${side}_DPAD` : null });
        const base = new T.Color(coatOf(painted.get(), key)?.colour ?? colour);
        this.pieces.set(key, { mesh, base, inside: inside ? `${side}_${inside}` : name === 'body_ringbody' ? `${side}_RING` : null, isPalm: PALM.test(name) });
        this.scene.add(mesh);
        if (name === 'ball') {
          own.computeBoundingSphere();
          const { center, radius } = own.boundingSphere!;
          mesh.geometry = new T.SphereGeometry(radius, 128, 96);
          mesh.position.copy(center);
          mesh.material.map = speckles();
          this.frames.set(key, { at: center, out: new T.Vector3(0, 1, 0), up: new T.Vector3(0, 0, -1), right: new T.Vector3(1, 0, 0), size: [radius * 2, radius * 2] });
        } else if (isWheel(key)) this.addWheel(key, mesh);
      }
      if (name === 'body_insert') this.addPanel(geometry);
      const isThumb = name.includes('THUMB');
      if (!isCap(name) && !/PADDLE|^dpad_pad$|^body_lcd$/.test(name)) continue;
      const right = topOf(geometry, isThumb, name === 'dpad_pad', /^R_R\d_C\d$/.test(name));
      const id = name === 'dpad_pad' ? 'R_DPAD' : name === 'body_lcd' ? 'R_LCD' : name;
      for (const [frame, part] of [[right, id], [mirrored(right), leftOf(id)]] as const) {
        this.frames.set(part, frame);
        if (isCap(part)) {
          const cap = new Cap(frame, part);
          this.caps.set(part, cap);
          this.scene.add(cap.mesh);
        } else if (part.endsWith('_LCD')) {
          // which half has the cable isn't known. The right one has it on the user's
          const glass = new Glass(frame, part.startsWith('R'));
          this.screens.set(part, glass);
          this.scene.add(glass.mesh);
        }
      }
    }
    // a layer's settings show on the right half's screen and fins
    const lcd = this.frames.get('R_LCD')!;
    this.frames.set('R_LAYER', { ...lcd, at: lcd.at.clone().addScaledVector(lcd.up, 24) });
    // what turns with a wheel
    for (const { mesh, inside } of this.pieces.values()) {
      if (inside && /hub|axle|gear|ringbody/.test(mesh.userData.key as string)) this.wheels.get(inside)!.group.attach(mesh);
    }
  }

  /** Where to look at the wing's led panel from: straight at its face. */
  private addPanel(insert: T.BufferGeometry) {
    const plate = this.pieces.get('R_PANEL_LOGO')!.mesh.geometry.toNonIndexed().getAttribute('position');
    const [a, b, c] = [0, 1, 2].map((i) => new T.Vector3().fromBufferAttribute(plate, i)) as [T.Vector3, T.Vector3, T.Vector3];
    const out = b.sub(a).cross(c.sub(a)).normalize();
    insert.computeBoundingBox();
    const at = insert.boundingBox!.getCenter(new T.Vector3());
    const up = new T.Vector3(0, 1, 0).projectOnPlane(out).normalize();
    const right = { at, out, up, right: up.clone().cross(out).normalize(), size: [insert.boundingBox!.max.z - insert.boundingBox!.min.z, 42] as [number, number] };
    this.frames.set('R_PANEL', right).set('L_PANEL', mirrored(right));
  }

  private addWheel(key: string, mesh: T.Mesh) {
    const { at, axis, radius } = axisOf(mesh.geometry);
    const isRing = key.endsWith('RING');
    // a top encoder is looked at from outside: its other end is in the shell
    if (!isRing && axis.x > 0 === key.startsWith('L')) axis.negate();
    const up = (isRing ? new T.Vector3(0, 0, -1) : new T.Vector3(0, 1, 0)).projectOnPlane(axis).normalize();
    const right = up.clone().cross(axis).normalize();
    const group = new T.Group();
    group.position.copy(at);
    this.scene.add(group);
    group.attach(mesh);
    // a top encoder's are level with its outer face, or the wheel would hide them
    let half = 0;
    const place = mesh.geometry.getAttribute('position') as T.BufferAttribute;
    for (let i = 0; i < place.count; i++) half = Math.max(half, new T.Vector3().fromBufferAttribute(place, i).sub(at).dot(axis));
    const arrow = (side: 1 | -1) => {
      const shape = new T.Shape();
      const [inner, outer, start, end] = isRing ? [1.12, 1.27, 99, 152] : [1.16, 1.27, 98, 150];
      const point = (r: number, degrees: number): [number, number] => {
        const a = (degrees * Math.PI) / 180;
        // the ring's are in front of it, where the thumb is
        return [side * r * radius * Math.cos(a), (isRing ? -1 : 1) * r * radius * Math.sin(a)];
      };
      const middle = (inner + outer) / 2;
      const wide = (outer - inner) * 1.25;
      const all: [number, number][] = [];
      for (let a = start; a <= end; a += 3) all.push(point(outer, a));
      all.push(point(middle + wide, end), point(middle, end + (isRing ? 13 : 17)), point(middle - wide, end));
      for (let a = end; a >= start; a -= 3) all.push(point(inner, a));
      all.forEach(([x, y], i) => (i ? shape.lineTo(x, y) : shape.moveTo(x, y)));
      const made = new T.Mesh(new T.ShapeGeometry(shape), new T.MeshBasicMaterial({ color: '#ffffff', transparent: true, side: T.DoubleSide, toneMapped: false }));
      made.position.copy(at).addScaledVector(axis, isRing ? 0 : half);
      made.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(right, up, axis));
      made.visible = false;
      made.userData.part = side === 1 ? 'turn-left' : 'turn-right';
      this.scene.add(made);
      return made;
    };
    this.frames.set(key, { at, out: axis, up, right, size: [radius * 2, radius * 2] });
    this.wheels.set(key, { group, axis, arrows: { left: arrow(1), right: arrow(-1) } });
  }

  /** What a part's camera is kept under: a dpad's five parts share one. */
  private static key = (part: string | null) => part?.replace(/_DPAD_.*/, '_DPAD') ?? null;

  // ---- the pointer

  hover(part: string | null) {
    if (part === this.hovered) return;
    this.hovered = part;
    this.pointed = performance.now();
    this.wake();
  }

  private hit(x: number, y: number) {
    const box = this.canvas.getBoundingClientRect();
    const ray = new T.Raycaster();
    ray.setFromCamera(new T.Vector2(((x - box.left) / box.width) * 2 - 1, 1 - ((y - box.top) / box.height) * 2), this.camera);
    const solid = (one: T.Object3D) => one.visible && ((one as T.Mesh).material as T.Material).opacity > 0.3;
    return ray.intersectObjects(this.scene.children, true).find(({ object }) => solid(object));
  }

  /** The part at a place in the window, or an encoder's arrow. */
  at(x: number, y: number): string | null {
    const hit = this.hit(x, y);
    if (hit?.object.userData.key?.endsWith('_body_bottom') && Math.abs(hit.point.x) > WING) return hit.point.x < 0 ? 'L_PANEL' : 'R_PANEL';
    const part = (hit?.object.userData.part as string | null | undefined) ?? null;
    if (!hit || !part?.endsWith('_DPAD')) return part;
    // its pieces are small, so whichever is nearest counts
    const near = (at: T.Vector3) => hit.point.distanceTo(at);
    const { at } = this.frames.get(part)!;
    const ways = ['UP', 'RIGHT', 'DOWN', 'LEFT'].map((way) => {
      const { geometry } = this.pieces.get(`${part}_${way}`)!.mesh;
      if (!geometry.boundingSphere) geometry.computeBoundingSphere();
      return { way, far: near(geometry.boundingSphere!.center) };
    });
    const best = ways.sort((a, b) => a.far - b.far)[0]!;
    return `${part}_${near(at) < best.far ? 'PRESS' : best.way}`;
  }

  /** The printed piece at a place. */
  pieceAt(x: number, y: number): string | null {
    const { object } = this.hit(x, y) ?? {};
    return (object?.userData.key as string | undefined) ?? null;
  }

  drag(x: number, y: number) {
    this.spin.x += x * 0.006;
    this.spin.y = Math.max(-1.1, Math.min(0.5, this.spin.y - y * 0.006));
    this.wake();
  }

  zoom(by: number) {
    this.spin.near = Math.max(0.3, Math.min(1.6, this.spin.near * Math.exp(by * 0.0015)));
    this.wake();
  }

  /** The wheel, with the pointer at a place in the window. A part is close already. */
  closer(by: number, x: number, y: number) {
    const box = this.canvas.getBoundingClientRect();
    if (this.hand.isTurning || !box.width) return;
    this.hand.zoom(by, ((x - box.left) / box.width) * 2 - 1, 1 - ((y - box.top) / box.height) * 2, this.view.part ? 0.35 : 0.15);
    this.wake();
  }

  /** Turns it for as long as it isn't let go. */
  turnBy(x: number, y: number) {
    this.hand.drag(x, y);
    this.wake();
  }

  letGo() {
    this.hand.letGo();
    this.wake();
  }

  /** Goes up whenever the camera is somewhere else, or the picture has another size. */
  moved = 0;

  /** Calls back with each new picture, for as long as what it returns isn't called. */
  follow(tell: () => void) {
    this.followers.add(tell);
    this.wake();
    return () => void this.followers.delete(tell);
  }

  /** The box round a part in the picture, in points. A wing's panel can't be seen from above, so it's the wing's top there. */
  box(part: string): [left: number, top: number, right: number, bottom: number] | null {
    const mesh = this.trays.find((tray) => tray.part === part)?.mesh ?? this.pieces.get(part)?.mesh ?? this.pieces.get(part.replace(/DPAD_PRESS$/, 'dpad_pad'))?.mesh;
    if (!mesh) return null;
    const { geometry } = mesh;
    if (!geometry.boundingBox) geometry.computeBoundingBox();
    const { min, max } = geometry.boundingBox!;
    let all: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
    const corner = new T.Vector3();
    for (const x of [min.x, max.x]) for (const y of [min.y, max.y]) for (const z of [min.z, max.z]) {
      corner.set(x, y, z).applyMatrix4(mesh.matrixWorld).project(this.camera);
      const [h, v] = [((corner.x + 1) / 2) * this.canvas.clientWidth, ((1 - corner.y) / 2) * this.canvas.clientHeight];
      all = [Math.min(all[0], h), Math.min(all[1], v), Math.max(all[2], h), Math.max(all[3], v)];
    }
    return all;
  }

  /** Where a part's lower edge is in the picture, in points. */
  spot(part: string): [number, number] | null {
    const frame = this.frames.get(Scene.key(part)!);
    if (!frame) return null;
    const at = frame.at.clone();
    const piece = part.includes('DPAD_') && this.pieces.get(part);
    if (piece) {
      piece.mesh.geometry.computeBoundingSphere();
      at.copy(piece.mesh.geometry.boundingSphere!.center);
    } else if (isCap(part)) at.addScaledVector(frame.up, frame.size[1] * -0.4);
    // its middle is where the trackball is
    else if (part.endsWith('_RING')) at.addScaledVector(frame.up, frame.size[1] * -0.46);
    at.project(this.camera);
    return [((at.x + 1) / 2) * this.canvas.clientWidth, ((1 - at.y) / 2) * this.canvas.clientHeight];
  }

  // ---- the camera

  /** Where the camera goes for what's shown. */
  private aim() {
    const { clientWidth: wide, clientHeight: high } = this.canvas;
    if (!wide || !high || !this.isReady) return;
    this.renderer.setSize(wide, high, false);
    this.camera.aspect = wide / high;
    const whole = this.placeOf(null);
    this.to = this.placeOf(this.view.part);
    this.now ??= this.from = whole;
    const { part } = this.view;
    this.through = part && !isWheel(part) && !/_(ball|LAYER)$/.test(part) ? this.inWay(part) : new Set();
  }

  private placeOf(part: string | null): Place {
    const tan = Math.tan((this.camera.fov * Math.PI) / 360);
    /** so that something this wide and high fits */
    const far = (w: number, h: number) => Math.max(h / 2 / tan, w / 2 / tan / this.camera.aspect);
    const frame = part && this.frames.get(Scene.key(part)!);
    if (!frame) {
      const hasPalm = this.view.hasPalm !== false;
      return { target: new T.Vector3(0, 20, hasPalm ? 42 : 12), way: new T.Vector3(0, 1, 0.3).normalize(), far: far(522, hasPalm ? 300 : 236) + 45, up: new T.Vector3(0, 0, -1) };
    }
    const { at, out, up, right, size } = frame;
    const [long, side] = [Math.max(...size), part.startsWith('L') ? -1 : 1];
    const from = (forward: number, down: number, across = 0) =>
      out.clone().multiplyScalar(forward).addScaledVector(up, -down).addScaledVector(right, across * side).normalize();
    const degrees = (n: number) => (n * Math.PI) / 180;
    // tilted back, so that its gear and its arrows both show
    if (part.endsWith('RING')) return { target: at.clone().addScaledVector(up, long * -0.1), way: from(Math.cos(degrees(45)), Math.sin(degrees(45))), far: far(long * 1.52, long * 1.3) + long / 2, up: out.clone() };
    // from outside, tilted towards the user and seen a bit from their side
    if (isWheel(part)) return { target: at.clone().addScaledVector(out, long * -0.18), way: from(Math.cos(degrees(30)), -Math.sin(degrees(30)), -Math.tan(degrees(30))), far: far(long * 1.45, long * 1.45) + long / 2, up: up.clone() };
    if (part.endsWith('_ball')) return { target: at.clone(), way: from(1, 0.35), far: far(long * 1.02, long * 1.02) + long / 2, up: up.clone() };
    if (part.endsWith('_LAYER')) return { target: at.clone(), way: from(1, 0.12), far: far(76, 108) + 12, up: up.clone() };
    if (part.endsWith('_PANEL')) return { target: at.clone(), way: out.clone(), far: far(size[0] * 1.2, size[1] * 1.3) + 12, up: up.clone() };
    const target = at.clone().addScaledVector(out, -3);
    if (part.includes('DPAD')) return { target, way: from(1, 0.28), far: far(long * 1.5, long * 1.5) + long / 2, up: up.clone() };
    // a thumb's key is looked in the face
    if (/THUMB|PADDLE/.test(part)) return { target, way: from(1, 0.3, 0.12), far: far(long * 1.75, long * 1.75) + long / 2, up: up.clone() };
    return { target, way: from(1, 0.85, 0.42), far: far(long * 2.1, long * 2.1) + long / 2, up: up.clone() };
  }

  /** What's between the camera and the part, so that it can be seen through. */
  private inWay(part: string): Set<string> {
    const key = Scene.key(part)!;
    const { at, up, right, out, size } = this.frames.get(key)!;
    const camera = this.to!.target.clone().addScaledVector(this.to!.way, this.to!.far);
    const found = new Set<string>();
    this.scene.updateMatrixWorld();
    for (const x of [-0.45, 0, 0.45]) for (const y of [-0.45, 0, 0.45]) {
      const from = at.clone().addScaledVector(right, x * size[0]).addScaledVector(up, y * size[1]).addScaledVector(out, 0.6);
      const way = camera.clone().sub(from);
      const ray = new T.Raycaster(from, way.clone().normalize(), 0, way.length());
      for (const [name, { mesh, inside }] of this.pieces) {
        if (inside || found.has(name) || Scene.key(mesh.userData.part as string | null) === key) continue;
        if (ray.intersectObject(mesh, false).length) found.add(name);
      }
    }
    return found;
  }

  private place(time: number, past: number): boolean {
    const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const go = isStill ? 1 : Math.min(1, Math.max(0, (time - this.started) / FLIGHT));
    const ease = go < 0.5 ? 4 * go ** 3 : 1 - (-2 * go + 2) ** 3 / 2;
    const [a, b] = [this.from ?? this.to!, this.to!];
    this.now = {
      target: a.target.clone().lerp(b.target, ease),
      way: a.way.clone().lerp(b.way, ease).normalize(),
      far: a.far * (b.far / a.far) ** ease,
      up: a.up.clone().lerp(b.up, ease).normalize(),
    };
    const { target, up, far } = this.now;
    const way = this.now.way.clone();
    if (this.view.isLoose) {
      way.applyAxisAngle(up.clone().cross(way).normalize(), this.spin.y).applyAxisAngle(new T.Vector3(0, 1, 0), -this.spin.x);
      up.applyAxisAngle(new T.Vector3(0, 1, 0), -this.spin.x);
    }
    const isByHand = this.hand.step(past, isStill);
    const { near, pan, turn } = this.hand;
    const half = far * Math.tan((this.camera.fov * Math.PI) / 360);
    const right = up.clone().cross(way).normalize();
    const pivot = target.clone().addScaledVector(right, pan[0] * half * this.camera.aspect).addScaledVector(way.clone().cross(right), pan[1] * half);
    if (turn[0] || turn[1]) {
      // it never goes over the top, where up and down would change places
      const angle = up.angleTo(way);
      way.applyAxisAngle(right, Math.max(TOP, Math.min(Math.PI - TOP, angle - turn[1])) - angle);
      for (const one of [way, up]) one.applyAxisAngle(new T.Vector3(0, 1, 0), -turn[0]);
    }
    const away = far * near * (this.view.isLoose ? this.spin.near : 1);
    this.camera.position.copy(pivot).addScaledVector(way, away);
    this.camera.up.copy(up);
    this.camera.lookAt(pivot);
    this.camera.near = Math.max(1, away / 20);
    this.camera.updateProjectionMatrix();
    return go < 1 || isByHand;
  }

  // ---- a picture

  private wake() {
    if (!this.frame && this.isReady && this.holders.length) this.frame = requestAnimationFrame(this.draw);
  }

  private draw = () => {
    this.frame = 0;
    const time = performance.now();
    const past = Math.min(50, time - this.last);
    this.last = time;
    if (!this.to) return;
    const before = this.camera.projectionMatrix.clone().multiply(this.camera.matrixWorldInverse);
    let isMoving = this.place(time, past);
    this.camera.updateMatrixWorld();
    if (!before.equals(this.camera.projectionMatrix.clone().multiply(this.camera.matrixWorldInverse))) this.moved++;
    const { part, looks, turn, roll, background, legends = 'printed', isDark, hasPalm = true, marked, isLoose, screen = '', scans, fins = [WHITE] } = this.view;
    this.scene.background = background ? new T.Color(background) : null;
    /** nearer to what it should be with each picture */
    const step = 1 - Math.exp(-past / 90);
    let isTicking = false;
    const light = (key: string, own?: Glow): Rgb => {
      if (!this.lights.has(key)) this.lights.set(key, new Light());
      const one = this.lights.get(key)!;
      const glow = isDark ? OFF : own ?? (looks[key] ?? UNLIT).glow;
      if (one.show(glow, time)) isMoving = true;
      if (glow.moves) isTicking = true;
      return one.now;
    };
    const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const isAlone = !!part && (isWheel(part) || part.endsWith('_ball'));
    const paint = painted.get();
    const fading = (since: number) => Math.max(0, 1 - (time - since) / 700);
    const flash = fading(this.flashed);
    const hover = isLoose ? fading(this.pointed) : 1;
    if (flash || (isLoose && this.hovered && hover)) isMoving = true;
    for (const [key, piece] of this.pieces) {
      const { mesh, base, inside, isPalm } = piece;
      const { material } = mesh;
      const coat = coatOf(paint, key);
      if (coat) {
        scratch.set(coat.colour);
        const off = Math.abs(base.r - scratch.r) + Math.abs(base.g - scratch.g) + Math.abs(base.b - scratch.b);
        if (off > 0.004) (isMoving = true), base.lerp(scratch, step);
        else base.copy(scratch);
        Object.assign(material, FINISHES[coat.finish]);
      }
      material.color.copy(base);
      material.emissive.set('#000000');
      if (isWheel(key) || key.includes('DPAD_')) {
        const isOther = !!part?.includes('DPAD_') && key !== part;
        const [r, g, b] = light(key);
        const most = Math.max(r, g, b);
        asColour(scratch, [r, g, b]);
        if (most > 0) {
          material.color.lerp(scratch, 0.7 * most);
          material.emissive.copy(scratch);
        }
        material.emissiveIntensity = (key.includes('DPAD_') ? 0.9 : 0.3) * (isOther ? 0.25 : 1);
      } else if (key.includes('_fins_')) {
        const [r, g, b] = light(key, fins[Number(key.at(-1)) - 1] ?? OFF);
        asColour(scratch, [r, g, b]);
        const lit = Math.max(r, g, b);
        // an unlit one is dim, except where its own colour is what's looked at
        if (!isLoose) material.color.multiplyScalar(0.62 + 0.38 * lit);
        material.color.lerp(scratch, 0.9 * lit);
        material.emissive.copy(scratch);
        material.emissiveIntensity = 0.55;
      } else if (key.includes('_PANEL_')) {
        asColour(scratch, light(key));
        material.color.lerp(scratch, 0.92);
        material.emissive.copy(scratch);
        material.emissiveIntensity = 0.75;
      } else if (inside && key.endsWith('_leds')) {
        asColour(material.emissive, light(inside));
        material.emissiveIntensity = 1.2;
      }
      const own = mesh.userData.part as string | null;
      const isHovered = !!this.hovered && !part && (own === this.hovered || key === this.hovered || (!!own && this.hovered.startsWith(`${own}_`)));
      const glow = Math.max(marked?.includes(key) ? flash * 0.4 : 0, isHovered ? hover * 0.35 : 0);
      if (glow) {
        material.emissive.set('#2f7fd6');
        material.emissiveIntensity = glow;
      }
      const isThere = inside ? inside === part || (key.endsWith('ringbody') && !isAlone) : isPalm && !hasPalm ? false : !isAlone || key === part;
      const wanted = !isThere ? 0 : this.through.has(key) ? 0.08 : 1;
      let { opacity } = material;
      opacity += (wanted - opacity) * step;
      if (Math.abs(wanted - opacity) < 0.01) opacity = wanted;
      else isMoving = true;
      const isClear = opacity < 1;
      if (material.transparent !== isClear) (material.transparent = isClear), (material.depthWrite = !isClear), (material.needsUpdate = true);
      material.opacity = opacity;
      mesh.visible = opacity > 0;
    }
    const lit = part?.endsWith('_PANEL') ? 1.6 : 0;
    if (Math.abs(lit - this.lamp.intensity) < 0.01) this.lamp.intensity = lit;
    else (isMoving = true), (this.lamp.intensity += (lit - this.lamp.intensity) * step);
    this.lamp.position.copy(this.camera.position).addScaledVector(this.camera.up, 90);
    this.lamp.target.position.copy(this.now!.target);
    for (const { mesh, part: own } of this.trays) {
      const isPointed = this.hovered === own;
      const wanted = part || isLoose || isDark ? 0 : isPointed ? 0.85 : 0;
      const { material } = mesh;
      if (Math.abs(wanted - material.opacity) < 0.01) material.opacity = wanted;
      else (isMoving = true), (material.opacity += (wanted - material.opacity) * step);
      material.color.set('#2f7fd6');
      mesh.visible = material.opacity > 0;
    }
    for (const [key, cap] of this.caps) {
      const { opacity } = this.pieces.get(key)!.mesh.material;
      cap.mesh.visible = opacity > 0.02;
      const { text, isBelow } = looks[key] ?? UNLIT;
      cap.show(light(key), legends === 'assigned' ? text : null, coatOf(paint, key)!.colour, !!isBelow, opacity);
    }
    for (const [key, glass] of this.screens) {
      const { opacity } = this.pieces.get(`${key[0]}_body_lcd`)!.mesh.material;
      glass.mesh.visible = opacity > 0.02;
      const at = glass.mesh.position.clone().project(this.camera);
      // it sparkles for as long as it can be seen
      const isSeen = opacity > 0.02 && Math.abs(at.x) < 1.4 && Math.abs(at.y) < 1.4;
      glass.show(isDark || !screen ? null : { layer: screen, isMouseLocked: false, scans }, time, !isSeen || isStill, opacity);
      if (isSeen && !isDark && screen) isTicking = true;
    }
    for (const [key, { group, axis, arrows }] of this.wheels) {
      for (const [side, arrow] of Object.entries(arrows)) {
        arrow.visible = key === part;
        arrow.material.opacity = turn === side ? 1 : 0.5;
      }
      // it turns the way its arrow points
      if (key === part && turn) (isMoving = true), group.rotateOnWorldAxis(axis, ((turn === 'left') === key.endsWith('RING') ? -1 : 1) * past * 0.0011);
    }
    if (part?.endsWith('_ball') && roll) (isMoving = true), this.pieces.get(part)!.mesh.rotateOnWorldAxis(new T.Vector3(0.35, 0, -1).normalize(), past * 0.0004 * (0.3 + roll * 14));
    this.renderer.render(this.scene, this.camera);
    this.drawn++;
    this.followers.forEach((tell) => tell());
    // nothing's drawn while nothing moves
    if (isMoving) this.wake();
    else if (isTicking && !isStill) this.ticks ||= window.setTimeout(() => ((this.ticks = 0), this.wake()), TICK);
  };
}

let one: Scene | null = null;
export const theScene = () => (one ??= new Scene());

/** A ball needs marks, or nobody sees it roll. */
function speckles(): T.CanvasTexture {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [1024, 512];
  const pen = canvas.getContext('2d')!;
  pen.fillStyle = '#ffffff';
  pen.fillRect(0, 0, 1024, 512);
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (let i = 0; i < 260; i++) {
    const y = Math.acos(1 - 2 * random()) / Math.PI;
    const r = 2 + random() * 5;
    pen.fillStyle = `rgb(70 80 95 / ${0.25 + random() * 0.5})`;
    pen.beginPath();
    pen.ellipse(random() * 1024, y * 512, r / Math.max(0.2, Math.sin(y * Math.PI)), r, 0, 0, 7);
    pen.fill();
  }
  const texture = new T.CanvasTexture(canvas);
  texture.colorSpace = T.SRGBColorSpace;
  return texture;
}

/** The four fins are one piece in the CAD file. The first is the one in front, as the firmware counts them. */
function apart(piece: T.Mesh): T.Mesh[] {
  const flat = piece.geometry.index ? piece.geometry.toNonIndexed() : piece.geometry;
  const place = flat.getAttribute('position');
  const across = new T.Vector3(0, -0.41, 0.91);
  const point = new T.Vector3();
  const corners: number[][] = [[], [], [], []];
  for (let i = 0; i < place.count; i += 3) {
    let at = 0;
    for (const k of [0, 1, 2]) at += point.fromBufferAttribute(place, i + k).dot(across) / 3;
    corners[at > -74.8 ? 0 : at > -83 ? 1 : at > -91.2 ? 2 : 3]!.push(i, i + 1, i + 2);
  }
  return corners.map((own, i) => {
    const geometry = new T.BufferGeometry();
    for (const [name, one] of Object.entries(flat.attributes)) {
      const { array, itemSize } = one as T.BufferAttribute;
      geometry.setAttribute(name, new T.Float32BufferAttribute(own.flatMap((at) => Array.from({ length: itemSize }, (_, k) => array[at * itemSize + k]!)), itemSize));
    }
    const mesh = new T.Mesh(geometry);
    mesh.name = `body_fins_${i + 1}`;
    return mesh;
  });
}
