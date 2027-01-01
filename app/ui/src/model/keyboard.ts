// The keyboard in 3D: both halves, the caps' legends and leds, and its screens.

import * as T from 'three';

import file from '../../../../devices/arcboard_mk22.glb?url';
import { FINISHES, coatOf, painted } from './coats.ts';
import { Cap, Glass } from './decal.ts';
import { axisOf, lineRound, mirrored, rimOf, topOf, turnFaces } from './frames.ts';
import { OFF, still } from './lights.ts';
import { type Moment, type Piece, type Place, Scene, UNLIT, asColour, isStill, load, meshesOf, radians, scratch } from './scene.ts';

/** The keyboard's middle to the inner edge of a half, in mm. */
const GAP = 6;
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
/** The middle of a dpad has no piece of its own, so what marks it is a circle this big, in mm. */
const MIDDLE = 2.9;
const isWheel = (part: string) => /_(RING|TOP_UPPER|TOP_LOWER)$/.test(part);
const isCap = (part: string) => /_R\d_C\d$|_THUMB_\d$/.test(part);

/** The left half mirrors the right one, so its columns and paddles count the other way, and left is right. */
const leftOf = (name: string) =>
  name.replace(/^R_/, 'L_').replace(/_C(\d)$/, (_, n) => `_C${7 - n}`).replace(/PADDLE_(\d)$/, (_, n) => `PADDLE_${4 - n}`)
    .replace(/DPAD_(LEFT|RIGHT)$/, (_, way) => `DPAD_${way === 'LEFT' ? 'RIGHT' : 'LEFT'}`);

/** The led tray is under the wing's top. It shows through that while it's pointed at, as the panel can't be seen from above. */
interface Tray {
  mesh: T.Mesh<T.BufferGeometry, T.MeshBasicMaterial>;
  part: string;
}
interface Printed extends Piece {
  isPalm: boolean;
}

class KeyboardScene extends Scene {
  protected override readonly pieces = new Map<string, Printed>();
  private readonly wheels = new Map<string, { group: T.Group; axis: T.Vector3; arrows: Record<'left' | 'right', T.Mesh<T.BufferGeometry, T.MeshBasicMaterial>> }>();
  private readonly caps = new Map<string, Cap>();
  private readonly screens = new Map<string, Glass>();
  private readonly trays: Tray[] = [];
  /** the lines round a dpad's ways and its middle: the chosen one's, and the one's that's pointed at */
  private readonly rims = new Map<string, T.Mesh<T.BufferGeometry, T.MeshBasicMaterial>[]>();
  /** The wing's face looks down and away from the sun, so it's lit from where it's seen. */
  private readonly lamp = new T.DirectionalLight('#ffffff', 0);

  constructor() {
    super(model);
    this.scene.add(this.lamp, this.lamp.target);
    painted.subscribe(() => this.wake());
  }

  protected override keyOf(part: string | null) {
    // a dpad's five share one
    return part?.replace(/_DPAD_.*/, '_DPAD') ?? null;
  }

  protected canSeeThrough(part: string) {
    return !isWheel(part) && !/_(ball|LAYER)$/.test(part);
  }

  /** A wing's panel can't be seen from above, so it's the wing's top there. */
  protected override meshOf(part: string) {
    return this.trays.find((tray) => tray.part === part)?.mesh ?? super.meshOf(part) ?? super.meshOf(part.replace(/DPAD_PRESS$/, 'dpad_pad'));
  }

  protected build(half: T.Object3D) {
    const meshes = meshesOf(half);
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
    for (const side of ['L', 'R']) this.addRims(`${side}_DPAD`);
    // a layer's settings show on the right half's screen and fins
    const lcd = this.frames.get('R_LCD')!;
    this.frames.set('R_LAYER', { ...lcd, at: lcd.at.clone().addScaledVector(lcd.up, 24) });
    // what turns with a wheel
    for (const { mesh, inside } of this.pieces.values()) {
      if (inside && /hub|axle|gear|ringbody/.test(mesh.userData.key as string)) this.wheels.get(inside)!.group.attach(mesh);
    }
  }

  private addRims(dpad: string) {
    const frame = this.frames.get(dpad)!;
    const { at, out, up, right } = frame;
    const pad = this.pieces.get(`${dpad[0]}_dpad_pad`)!.mesh;
    pad.updateMatrixWorld();
    const middle = Array.from({ length: 48 }, (_, i) => {
      const angle = (i / 24) * Math.PI;
      const over = at.clone().addScaledVector(right, MIDDLE * Math.cos(angle)).addScaledVector(up, MIDDLE * Math.sin(angle)).addScaledVector(out, 5);
      // the pad isn't flat
      return new T.Raycaster(over, out.clone().negate()).intersectObject(pad)[0]?.point ?? over.addScaledVector(out, -5);
    });
    const rims = ['UP', 'RIGHT', 'DOWN', 'LEFT'].map((way) => [`${dpad}_${way}`, rimOf(this.pieces.get(`${dpad}_${way}`)!.mesh.geometry, out)] as const);
    for (const [part, rim] of [...rims, [`${dpad}_PRESS`, middle] as const]) {
      // white with a dark edge, so that it's seen on any led and any paint
      this.rims.set(part, ([['#000000', 0.15, 0.95], ['#ffffff', 0.3, 0.8]] as const).map(([color, from, to], i) => {
        const material = new T.MeshBasicMaterial({ color, transparent: true, opacity: 0, depthTest: false, depthWrite: false, toneMapped: false, side: T.DoubleSide });
        const mesh = new T.Mesh(lineRound(rim, frame, from, to), material);
        mesh.renderOrder = 6 + i;
        mesh.visible = false;
        // a click goes to what's under it
        mesh.raycast = () => {};
        this.scene.add(mesh);
        return mesh;
      }));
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

  /** The part at a place in the window, or an encoder's arrow. */
  override at(x: number, y: number): string | null {
    const hit = this.hit(x, y);
    if (hit?.object.userData.key?.endsWith('_body_bottom') && Math.abs(hit.point.x) > WING) return hit.point.x < 0 ? 'L_PANEL' : 'R_PANEL';
    const part = (hit?.object.userData.part as string | null | undefined) ?? null;
    if (!hit || !part?.endsWith('_DPAD')) return part;
    // its pieces are small, so whichever is nearest counts. That's level with them, as one sees deep into the hole in the middle
    const ways = ['UP', 'RIGHT', 'DOWN', 'LEFT'].map((way) => {
      const { geometry } = this.pieces.get(`${part}_${way}`)!.mesh;
      if (!geometry.boundingSphere) geometry.computeBoundingSphere();
      return { way, at: geometry.boundingSphere!.center };
    });
    const middle = ways.reduce((sum, { at }) => sum.addScaledVector(at, 1 / 4), new T.Vector3());
    const eye = this.camera.position;
    const level = new T.Plane().setFromNormalAndCoplanarPoint(this.frames.get(part)!.out, middle);
    const point = new T.Ray(eye, hit.point.clone().sub(eye).normalize()).intersectPlane(level, new T.Vector3()) ?? hit.point;
    const best = [...ways, { way: 'PRESS', at: middle }].sort((a, b) => a.at.distanceTo(point) - b.at.distanceTo(point))[0]!;
    return `${part}_${best.way}`;
  }

  /** At a part's lower edge. */
  protected override spotOf(part: string) {
    const frame = this.frames.get(this.keyOf(part)!);
    if (!frame) return null;
    const at = frame.at.clone();
    const piece = part.includes('DPAD_') && this.pieces.get(part);
    if (piece) {
      piece.mesh.geometry.computeBoundingSphere();
      at.copy(piece.mesh.geometry.boundingSphere!.center);
    } else if (isCap(part)) at.addScaledVector(frame.up, frame.size[1] * -0.4);
    // its middle is where the trackball is
    else if (part.endsWith('_RING')) at.addScaledVector(frame.up, frame.size[1] * -0.46);
    return at;
  }

  protected placeOf(part: string | null): Place {
    const frame = part && this.frames.get(this.keyOf(part)!);
    if (!frame) {
      const hasPalm = this.view.hasPalm !== false;
      return this.placeFor(new T.Vector3(0, 1, 0.3).normalize(), (key) => hasPalm || !this.pieces.get(key)!.isPalm);
    }
    const { at, out, up, right, size } = frame;
    const [long, side] = [Math.max(...size), part.startsWith('L') ? -1 : 1];
    const from = (forward: number, down: number, across = 0) =>
      out.clone().multiplyScalar(forward).addScaledVector(up, -down).addScaledVector(right, across * side).normalize();
    if (part.endsWith('RING')) {
      // low, as the user has it in front of them. From further away it's a bit steeper, or its arrows would cover it
      const far = this.farFor(long * 1.5, long * 0.67);
      const tilt = radians(54 + (13 * long) / far);
      return { target: at.clone().addScaledVector(up, long * -0.1).addScaledVector(out, (-0.15 * long ** 2) / far), way: from(Math.cos(tilt), Math.sin(tilt)), far, up: out.clone() };
    }
    // from outside, tilted towards the user and seen a bit from their side
    if (isWheel(part)) return { target: at.clone().addScaledVector(out, long * -0.18), way: from(Math.cos(radians(30)), -Math.sin(radians(30)), -Math.tan(radians(30))), far: this.farFor(long * 1.45, long * 1.45) + long / 2, up: up.clone() };
    if (part.endsWith('_ball')) return { target: at.clone(), way: from(1, 0.35), far: this.farFor(long * 1.02, long * 1.02) + long / 2, up: up.clone() };
    if (part.endsWith('_LAYER')) return { target: at.clone(), way: from(1, 0.12), far: this.farFor(76, 108) + 12, up: up.clone() };
    if (part.endsWith('_PANEL')) return { target: at.clone(), way: out.clone(), far: this.farFor(size[0] * 1.2, size[1] * 1.3) + 12, up: up.clone() };
    const target = at.clone().addScaledVector(out, -3);
    if (part.includes('DPAD')) return { target, way: from(1, 0.28), far: this.farFor(long * 1.5, long * 1.5) + long / 2, up: up.clone() };
    // a thumb's key is looked in the face
    if (/THUMB|PADDLE/.test(part)) return { target, way: from(1, 0.3, 0.12), far: this.farFor(long * 1.75, long * 1.75) + long / 2, up: up.clone() };
    return { target, way: from(1, 0.85, 0.42), far: this.farFor(long * 2.1, long * 2.1) + long / 2, up: up.clone() };
  }

  protected paint(now: Moment) {
    const { time, past, step } = now;
    const { part, looks, turn, roll, legends = 'printed', isDark, hasPalm = true, isLoose, screen = '', scans, fins = [WHITE] } = this.view;
    const isAlone = !!part && (isWheel(part) || part.endsWith('_ball'));
    const paint = painted.get();
    for (const [key, piece] of this.pieces) {
      const { mesh, base, inside, isPalm } = piece;
      const { material } = mesh;
      const coat = coatOf(paint, key);
      if (coat) {
        scratch.set(coat.colour);
        const off = Math.abs(base.r - scratch.r) + Math.abs(base.g - scratch.g) + Math.abs(base.b - scratch.b);
        if (off > 0.004) (this.isMoving = true), base.lerp(scratch, step);
        else base.copy(scratch);
        Object.assign(material, FINISHES[coat.finish]);
      }
      material.color.copy(base);
      material.emissive.set('#000000');
      if (isWheel(key) || key.includes('DPAD_')) {
        const isOther = !!part?.includes('DPAD_') && key !== part;
        const [r, g, b] = this.light(key, time);
        const most = Math.max(r, g, b);
        asColour(scratch, [r, g, b]);
        if (most > 0) {
          material.color.lerp(scratch, 0.7 * most);
          material.emissive.copy(scratch);
        }
        material.emissiveIntensity = (key.includes('DPAD_') ? 0.9 : 0.3) * (isOther ? 0.25 : 1);
      } else if (key.includes('_fins_')) {
        const [r, g, b] = this.light(key, time, fins[Number(key.at(-1)) - 1] ?? OFF);
        asColour(scratch, [r, g, b]);
        const lit = Math.max(r, g, b);
        // an unlit one is dim, except where its own colour is what's looked at
        if (!isLoose) material.color.multiplyScalar(0.62 + 0.38 * lit);
        material.color.lerp(scratch, 0.9 * lit);
        material.emissive.copy(scratch);
        material.emissiveIntensity = 0.55;
      } else if (key.includes('_PANEL_')) {
        asColour(scratch, this.light(key, time));
        material.color.lerp(scratch, 0.92);
        material.emissive.copy(scratch);
        material.emissiveIntensity = 0.75;
      } else if (inside && key.endsWith('_leds')) {
        asColour(material.emissive, this.light(inside, time));
        material.emissiveIntensity = 1.2;
      }
      const isThere = inside ? inside === part || (key.endsWith('ringbody') && !isAlone) : isPalm && !hasPalm ? false : !isAlone || key === part;
      this.finish(key, piece, isThere, now);
    }
    const lit = part?.endsWith('_PANEL') ? 1.6 : 0;
    if (Math.abs(lit - this.lamp.intensity) < 0.01) this.lamp.intensity = lit;
    else (this.isMoving = true), (this.lamp.intensity += (lit - this.lamp.intensity) * step);
    this.lamp.position.copy(this.camera.position).addScaledVector(this.camera.up, 90);
    this.lamp.target.position.copy(this.now!.target);
    for (const { mesh, part: own } of this.trays) {
      const isPointed = this.hovered === own;
      const wanted = part || isLoose || isDark ? 0 : isPointed ? 0.85 : 0;
      const { material } = mesh;
      if (Math.abs(wanted - material.opacity) < 0.01) material.opacity = wanted;
      else (this.isMoving = true), (material.opacity += (wanted - material.opacity) * step);
      material.color.set('#2f7fd6');
      mesh.visible = material.opacity > 0;
    }
    for (const [key, lines] of this.rims) {
      const isNear = !!part && this.keyOf(part) === this.keyOf(key);
      const wanted = !isNear ? 0 : key === part ? 1 : key === this.hovered ? 0.45 : 0;
      for (const { material } of lines) {
        if (Math.abs(wanted - material.opacity) < 0.01) material.opacity = wanted;
        else (this.isMoving = true), (material.opacity += (wanted - material.opacity) * step);
      }
      for (const mesh of lines) mesh.visible = mesh.material.opacity > 0;
    }
    for (const [key, cap] of this.caps) {
      const { opacity } = this.pieces.get(key)!.mesh.material;
      cap.mesh.visible = opacity > 0.02;
      const { text, isBelow } = looks[key] ?? UNLIT;
      cap.show(this.light(key, time), legends === 'assigned' ? text : null, coatOf(paint, key)!.colour, !!isBelow, opacity);
    }
    for (const [key, glass] of this.screens) {
      const { opacity } = this.pieces.get(`${key[0]}_body_lcd`)!.mesh.material;
      glass.mesh.visible = opacity > 0.02;
      const at = glass.mesh.position.clone().project(this.camera);
      // it sparkles for as long as it can be seen
      const isSeen = opacity > 0.02 && Math.abs(at.x) < 1.4 && Math.abs(at.y) < 1.4;
      glass.show(isDark || !screen ? null : { layer: screen, isMouseLocked: false, scans }, time, !isSeen || isStill(), opacity);
      if (isSeen && !isDark && screen) this.isTicking = true;
    }
    for (const [key, { group, axis, arrows }] of this.wheels) {
      for (const [side, arrow] of Object.entries(arrows)) {
        arrow.visible = key === part;
        arrow.material.opacity = turn === side ? 1 : 0.5;
      }
      // it turns the way its arrow points
      if (key === part && turn) (this.isMoving = true), group.rotateOnWorldAxis(axis, ((turn === 'left') === key.endsWith('RING') ? -1 : 1) * past * 0.0011);
    }
    if (part?.endsWith('_ball') && roll) (this.isMoving = true), this.pieces.get(part)!.mesh.rotateOnWorldAxis(new T.Vector3(0.35, 0, -1).normalize(), past * 0.0004 * (0.3 + roll * 14));
  }
}

const model = load(file);
let one: KeyboardScene | null = null;
export const theKeyboard = (): Scene => (one ??= new KeyboardScene());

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
