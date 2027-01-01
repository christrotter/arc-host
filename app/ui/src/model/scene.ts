// A device in 3D, from its CAD file, and a camera that flies to a part: what the keyboard's (`keyboard.ts`) and the pedals'
// (`pedals.ts`) have in common. There's one of each for the whole window: whatever shows it last has it, so opening an editor goes
// on from where the camera was.

import * as T from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { toCreasedNormals } from 'three/addons/utils/BufferGeometryUtils.js';

import { Hand, type Kept } from './hand.ts';
import type { Frame } from './frames.ts';
import { type Glow, Light, OFF, type Rgb } from './lights.ts';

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
  /** the lights between the pedals */
  tunnels?: Glow;
  /** what's on the real caps, or what their keys do */
  legends?: 'printed' | 'assigned';
  /** which way an encoder turns right now */
  turn?: Turn;
  /** how fast a trackball rolls, 0 to 1 */
  roll?: number;
  background?: string | null;
  /** something else is over it, so nothing's drawn */
  isCovered?: boolean;
  isDark?: boolean;
  hasPalm?: boolean;
  /** it can be turned with a drag, and the wheel brings it closer */
  isLoose?: boolean;
  /** pieces that light up for a moment when they're chosen: any longer and their colour couldn't be seen */
  marked?: string[];
}

const FLIGHT = 950;
/** The least between straight up and where it's seen from, in radians. */
const TOP = 0.25;
/** What only moves by itself is drawn this often, in ms: leds as often as the keyboard's own, and the screens' sparkle. */
const TICK = 50;
export const UNLIT: Shown = { text: '', glow: OFF };

export interface Piece {
  mesh: T.Mesh<T.BufferGeometry, T.MeshStandardMaterial>;
  /** without a light on it, on its way to the paint's */
  base: T.Color;
  /** what's inside an encoder is only there for that one */
  inside: string | null;
}
export interface Place {
  target: T.Vector3;
  way: T.Vector3;
  far: number;
  up: T.Vector3;
}
export interface Holder {
  box: HTMLElement;
  view: View;
}

/** A model that `tools/` made. */
export const load = (file: string) => new GLTFLoader().loadAsync(file).then(({ scene }) => {
  scene.traverse((one) => void (one instanceof T.Mesh && (one.geometry = toCreasedNormals(one.geometry, 0.62))));
  return scene;
});
export const meshesOf = (all: T.Object3D) => {
  const meshes: T.Mesh[] = [];
  all.traverse((one) => void (one instanceof T.Mesh && meshes.push(one)));
  return meshes;
};
export const scratch = new T.Color();
export const asColour = (to: T.Color, [r, g, b]: Rgb) => to.setRGB(r, g, b, T.SRGBColorSpace);
export const radians = (degrees: number) => (degrees * Math.PI) / 180;
export const isStill = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** What a picture is made for. */
export interface Moment {
  time: number;
  /** since the last one, in ms */
  past: number;
  /** how much nearer everything gets to what it should be */
  step: number;
}

export abstract class Scene {
  readonly canvas = document.createElement('canvas');
  /** how many pictures it has drawn: none while nothing moves */
  drawn = 0;
  protected readonly scene = new T.Scene();
  protected readonly camera = new T.PerspectiveCamera(28, 1, 1, 4000);
  protected readonly pieces = new Map<string, Piece>();
  protected readonly frames = new Map<string, Frame>();
  protected view: View = { part: null, looks: {} };
  protected now: Place | null = null;
  protected hovered: string | null = null;
  /** whether the next picture is needed at once, or in a while, for what moves by itself */
  protected isMoving = false;
  protected isTicking = false;
  private readonly renderer = new T.WebGLRenderer({ canvas: this.canvas, antialias: true, alpha: true });
  private readonly lights = new Map<string, Light>();
  private readonly holders: Holder[] = [];
  private from: Place | null = null;
  private to: Place | null = null;
  private started = -Infinity;
  private spin = { x: 0, y: 0, near: 1 };
  private readonly hand = new Hand();
  /** how the whole picture was locked, for when it's back from a part or another page */
  private kept: Kept | null = null;
  private through = new Set<string>();
  private isReady = false;
  private frame = 0;
  private ticks = 0;
  private last = 0;
  /** what's laid over the picture and has to stay on its parts */
  private readonly followers = new Set<() => void>();
  private flashed = -Infinity;
  private pointed = -Infinity;

  constructor(model: Promise<T.Object3D>) {
    this.canvas.className = 'picture';
    this.renderer.setPixelRatio(Math.min(2, devicePixelRatio));
    // made for things whose colours have to be right
    this.renderer.toneMapping = T.NeutralToneMapping;
    this.scene.environment = new T.PMREMGenerator(this.renderer).fromScene(new RoomEnvironment(), 0.04).texture;
    this.scene.environmentIntensity = 0.55;
    const sun = new T.DirectionalLight('#ffffff', 1.7);
    sun.position.set(-160, 320, -60);
    this.scene.add(new T.HemisphereLight('#ffffff', '#6a6d72', 0.7), sun);
    new ResizeObserver(() => {
      this.aim();
      this.wake();
    }).observe(this.canvas);
    void model.then((made) => {
      this.build(made);
      this.isReady = true;
      this.canvas.dataset.ready = 'true';
      this.aim();
      this.wake();
    });
  }

  // ---- what each device has of its own

  /** Puts its pieces and frames in. */
  protected abstract build(model: T.Object3D): void;
  protected abstract placeOf(part: string | null): Place;
  /** Gives everything its colours for a picture. */
  protected abstract paint(now: Moment): void;
  /** Whether what's in front of a part is seen through when the camera's at it. */
  protected abstract canSeeThrough(part: string): boolean;
  /** What a part's camera is kept under: several can share one. */
  protected keyOf(part: string | null) {
    return part;
  }
  protected meshOf(part: string): T.Mesh | undefined {
    return this.pieces.get(part)?.mesh;
  }

  // ---- who shows it

  enter(holder: Holder) {
    // the first one starts with all of it, and goes to its part from there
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
    const isOther = this.keyOf(view.part) !== this.keyOf(this.view.part) || !this.now;
    if (view.marked && view.marked.join() !== this.view.marked?.join()) this.flashed = performance.now();
    const isFitted = view.hasPalm === this.view.hasPalm;
    if (isOther && !this.view.part) this.kept = this.hand.kept;
    this.view = view;
    if (isOther) {
      this.spin = { x: 0, y: 0, near: 1 };
      this.hand.reset((!view.part && this.kept) || undefined);
      this.from = this.now;
      this.started = performance.now();
      this.aim();
    } else if (!isFitted) {
      // there's less or more to fit in
      this.from = this.now;
      this.started = performance.now();
      this.aim();
    }
    this.wake();
  }

  // ---- the pointer

  hover(part: string | null) {
    if (part === this.hovered) return;
    this.hovered = part;
    this.pointed = performance.now();
    this.wake();
  }

  protected hit(x: number, y: number) {
    const box = this.canvas.getBoundingClientRect();
    const ray = new T.Raycaster();
    ray.setFromCamera(new T.Vector2(((x - box.left) / box.width) * 2 - 1, 1 - ((y - box.top) / box.height) * 2), this.camera);
    const solid = (one: T.Object3D) => one.visible && ((one as T.Mesh).material as T.Material).opacity > 0.3;
    return ray.intersectObjects(this.scene.children, true).find(({ object }) => solid(object));
  }

  /** The part at a place in the window. */
  at(x: number, y: number): string | null {
    return (this.hit(x, y)?.object.userData.part as string | null | undefined) ?? null;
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

  /** It stays turned, until it's put back. */
  lock() {
    this.hand.lock();
    this.wake();
  }

  get isLocked() {
    return this.hand.isLocked;
  }

  get isAway() {
    return this.hand.isAway || !!(this.view.isLoose && (this.spin.x || this.spin.y || this.spin.near !== 1));
  }

  /** As it was before the user turned it or came closer. */
  putBack() {
    this.hand.reset();
    this.spin = { x: 0, y: 0, near: 1 };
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

  /** The box round a part in the picture, in points. */
  box(part: string): [left: number, top: number, right: number, bottom: number] | null {
    const mesh = this.meshOf(part);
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

  /** Where a part's marks go in the picture, in points. */
  spot(part: string): [number, number] | null {
    const at = this.spotOf(part)?.project(this.camera);
    return at ? [((at.x + 1) / 2) * this.canvas.clientWidth, ((1 - at.y) / 2) * this.canvas.clientHeight] : null;
  }

  /** The same in the scene. */
  protected spotOf(part: string): T.Vector3 | null {
    return this.frames.get(part)?.at.clone() ?? null;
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
    this.through = part && this.canSeeThrough(part) ? this.inWay(part) : new Set();
  }

  /** How far away something this wide and high fits. */
  protected farFor(wide: number, high: number) {
    const tan = Math.tan(radians(this.camera.fov) / 2);
    return Math.max(high / 2 / tan, wide / 2 / tan / this.camera.aspect);
  }

  /** The outermost points of the bodies, which are all that a whole picture has to fit. */
  private edges: { key: string; points: T.Vector3[] }[] | null = null;
  private edgesOf() {
    const ways: T.Vector3[] = [];
    for (const x of [-1, 0, 1]) for (const y of [-1, 0, 1]) for (const z of [-1, 0, 1]) if (x || y || z) ways.push(new T.Vector3(x, y, z).normalize());
    return [...this.pieces].filter(([key]) => /_body_(?!ringbody)/.test(key)).map(([key, { mesh }]) => {
      const place = mesh.geometry.getAttribute('position');
      const most = ways.map(() => ({ far: -Infinity, at: 0 }));
      const point = new T.Vector3();
      for (let i = 0; i < place.count; i += 3) {
        point.fromBufferAttribute(place as T.BufferAttribute, i);
        ways.forEach((way, k) => {
          const far = point.dot(way);
          if (far > most[k]!.far) most[k] = { far, at: i };
        });
      }
      return { key, points: [...new Set(most.map(({ at }) => at))].map((at) => new T.Vector3().fromBufferAttribute(place as T.BufferAttribute, at)) };
    });
  }

  /** The nearest place from where all of what counts can be seen, looked at along `way`. What's over in height is shared out
   * above and below, or with `above`, which is kept free there (in points), it's all below. */
  protected placeFor(way: T.Vector3, counts: (key: string, point: T.Vector3) => boolean, above?: number): Place {
    const MARGIN = 4;
    const up = new T.Vector3(0, 0, -1);
    const right = up.clone().cross(way).normalize();
    const over = way.clone().cross(right);
    const high = Math.tan(radians(this.camera.fov) / 2);
    const wide = high * this.camera.aspect;
    const top = high * (1 - (2 * (above ?? 0)) / this.canvas.clientHeight);
    const [x, y] = [[Infinity, -Infinity], [Infinity, -Infinity]] as [[number, number], [number, number]];
    for (const { key, points } of (this.edges ??= this.edgesOf())) for (const point of points) {
      if (!counts(key, point)) continue;
      const deep = point.dot(way);
      for (const [edge, at, less, more] of [[x, point.dot(right), wide, wide], [y, point.dot(over), high, top]] as const) {
        edge[0] = Math.min(edge[0], at - MARGIN - less * deep);
        edge[1] = Math.max(edge[1], at + MARGIN + more * deep);
      }
    }
    const far = Math.max((x[1] - x[0]) / 2 / wide, (y[1] - y[0]) / (high + top));
    const spare = (high + top) * far - (y[1] - y[0]);
    const target = right.clone().multiplyScalar((x[0] + x[1]) / 2).addScaledVector(over, y[1] + (above === undefined ? spare / 2 : 0) - top * far);
    return { target, way, far, up };
  }

  /** What's between the camera and the part, so that it can be seen through. */
  private inWay(part: string): Set<string> {
    const key = this.keyOf(part)!;
    const { at, up, right, out, size } = this.frames.get(key)!;
    const camera = this.to!.target.clone().addScaledVector(this.to!.way, this.to!.far);
    const found = new Set<string>();
    this.scene.updateMatrixWorld();
    for (const x of [-0.45, 0, 0.45]) for (const y of [-0.45, 0, 0.45]) {
      const from = at.clone().addScaledVector(right, x * size[0]).addScaledVector(up, y * size[1]).addScaledVector(out, 0.6);
      const way = camera.clone().sub(from);
      const ray = new T.Raycaster(from, way.clone().normalize(), 0, way.length());
      for (const [name, { mesh, inside }] of this.pieces) {
        if (inside || found.has(name) || this.keyOf(mesh.userData.part as string | null) === key) continue;
        if (ray.intersectObject(mesh, false).length) found.add(name);
      }
    }
    return found;
  }

  private place(time: number, past: number): boolean {
    const isCalm = isStill();
    const go = isCalm ? 1 : Math.min(1, Math.max(0, (time - this.started) / FLIGHT));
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
    const isByHand = this.hand.step(past, isCalm);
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

  protected wake() {
    if (!this.frame && this.isReady && this.holders.length && !this.view.isCovered) this.frame = requestAnimationFrame(this.draw);
  }

  /** What a led shows now: what the view says of its part, or something else. */
  protected light(key: string, time: number, own?: Glow): Rgb {
    if (!this.lights.has(key)) this.lights.set(key, new Light());
    const one = this.lights.get(key)!;
    const glow = this.view.isDark ? OFF : own ?? (this.view.looks[key] ?? UNLIT).glow;
    if (one.show(glow, time)) this.isMoving = true;
    if (glow.moves) this.isTicking = true;
    return one.now;
  }

  /** Lights a piece up that's pointed at or marked, and has it come or go. */
  protected finish(key: string, { mesh }: Piece, isThere: boolean, { time, step }: Moment) {
    const { part, marked, isLoose } = this.view;
    const { material } = mesh;
    const fading = (since: number) => Math.max(0, 1 - (time - since) / 700);
    const flash = fading(this.flashed);
    const hover = isLoose ? fading(this.pointed) : 1;
    if (flash || (isLoose && this.hovered && hover)) this.isMoving = true;
    const own = mesh.userData.part as string | null;
    const isHovered = !!this.hovered && !part && (own === this.hovered || key === this.hovered || (!!own && this.hovered.startsWith(`${own}_`)));
    const glow = Math.max(marked?.includes(key) ? flash * 0.4 : 0, isHovered ? hover * 0.35 : 0);
    if (glow) {
      material.emissive.set('#2f7fd6');
      material.emissiveIntensity = glow;
    }
    const wanted = !isThere ? 0 : this.through.has(key) ? 0.08 : 1;
    let { opacity } = material;
    opacity += (wanted - opacity) * step;
    if (Math.abs(wanted - opacity) < 0.01) opacity = wanted;
    else this.isMoving = true;
    const isClear = opacity < 1;
    if (material.transparent !== isClear) (material.transparent = isClear), (material.depthWrite = !isClear), (material.needsUpdate = true);
    material.opacity = opacity;
    mesh.visible = opacity > 0;
  }

  private draw = () => {
    this.frame = 0;
    const time = performance.now();
    const past = Math.min(50, time - this.last);
    this.last = time;
    if (!this.to) return;
    const before = this.camera.projectionMatrix.clone().multiply(this.camera.matrixWorldInverse);
    this.isMoving = this.place(time, past);
    this.isTicking = false;
    this.camera.updateMatrixWorld();
    if (!before.equals(this.camera.projectionMatrix.clone().multiply(this.camera.matrixWorldInverse))) this.moved++;
    const { background } = this.view;
    this.scene.background = background ? new T.Color(background) : null;
    this.paint({ time, past, step: 1 - Math.exp(-past / 90) });
    this.renderer.render(this.scene, this.camera);
    this.drawn++;
    this.followers.forEach((tell) => tell());
    // nothing's drawn while nothing moves
    if (this.isMoving) this.wake();
    else if (this.isTicking && !isStill()) this.ticks ||= window.setTimeout(() => ((this.ticks = 0), this.wake()), TICK);
  };
}
