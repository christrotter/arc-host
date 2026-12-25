// Outlines of shapes: closed rings of points, y down, as flat lists [x, y, x, y, …]. A shape can have several.

export type Ring = number[];
export type Outline = Ring[];
export type Point = [x: number, y: number];
/** An affine map, as SVG writes it: x' = a·x + c·y + e, y' = b·x + d·y + f. */
export type Matrix = [a: number, b: number, c: number, d: number, e: number, f: number];

const RADIANS = Math.PI / 180;

/** Degrees, from 3 o'clock and clockwise on screen. */
function arc(ring: Ring, x: number, y: number, radius: number, from: number, to: number) {
  const steps = Math.max(2, Math.ceil(Math.abs(to - from) / 9));
  for (let i = 0; i <= steps; i++) {
    const angle = (from + ((to - from) * i) / steps) * RADIANS;
    ring.push(x + radius * Math.cos(angle), y + radius * Math.sin(angle));
  }
}

export function circle(x: number, y: number, radius: number): Outline {
  const ring: Ring = [];
  arc(ring, x, y, radius, 0, 360);
  return [ring];
}

export const box = (x: number, y: number, width: number, height: number): Outline => [
  [x, y, x + width, y, x + width, y + height, x, y + height],
];

export function roundBox(x: number, y: number, width: number, height: number, radius: number): Outline {
  const r = Math.min(radius, width / 2, height / 2);
  const ring: Ring = [];
  arc(ring, x + width - r, y + r, r, -90, 0);
  arc(ring, x + width - r, y + height - r, r, 0, 90);
  arc(ring, x + r, y + height - r, r, 90, 180);
  arc(ring, x + r, y + r, r, 180, 270);
  return [ring];
}

/** A piece of a ring between two angles. */
export function sector(x: number, y: number, outer: number, inner: number, from: number, to: number): Outline {
  const ring: Ring = [];
  arc(ring, x, y, outer, from, to);
  arc(ring, x, y, inner, to, from);
  return [ring];
}

/** A polygon with its corners rounded, each by at most half its shorter side. */
export function roundPolygon(corners: Point[], radius: number): Outline {
  const ring: Ring = [];
  corners.forEach(([x, y], i) => {
    const [ax, ay] = corners[(i + corners.length - 1) % corners.length]!;
    const [bx, by] = corners[(i + 1) % corners.length]!;
    const [toA, toB] = [Math.hypot(ax - x, ay - y), Math.hypot(bx - x, by - y)];
    const [ux, uy, vx, vy] = [(ax - x) / toA, (ay - y) / toA, (bx - x) / toB, (by - y) / toB];
    const half = Math.acos(Math.max(-1, Math.min(1, ux * vx + uy * vy))) / 2;
    const r = Math.min(radius, Math.min(toA, toB) / 2);
    const cut = r / Math.tan(half);
    if (!(cut > 0.01) || half > 1.55) {
      ring.push(x, y);
      return;
    }
    const middle = Math.hypot(ux + vx, uy + vy);
    const away = r / Math.sin(half) / middle;
    const [cx, cy] = [x + (ux + vx) * away, y + (uy + vy) * away];
    const from = Math.atan2(y + uy * cut - cy, x + ux * cut - cx) / RADIANS;
    let to = Math.atan2(y + vy * cut - cy, x + vx * cut - cx) / RADIANS;
    while (to - from > 180) to -= 360;
    while (to - from < -180) to += 360;
    arc(ring, cx, cy, r, from, to);
  });
  return [ring];
}

export const mapPoint = ([a, b, c, d, e, f]: Matrix, x: number, y: number): Point => [
  a * x + c * y + e,
  b * x + d * y + f,
];

export function mapped(outline: Outline, matrix: Matrix): Outline {
  return outline.map((ring) => {
    const out: Ring = [];
    for (let i = 0; i < ring.length; i += 2) out.push(...mapPoint(matrix, ring[i]!, ring[i + 1]!));
    return out;
  });
}

/** Turned and scaled round a point. */
export function placed(x: number, y: number, degrees: number, scale: number): Matrix {
  const [c, s] = [Math.cos(degrees * RADIANS) * scale, Math.sin(degrees * RADIANS) * scale];
  return [c, s, -s, c, x, y];
}

/** [left, top, right, bottom] */
export type Bounds = [number, number, number, number];

export function bounds(outline: Outline): Bounds {
  const all: Bounds = [Infinity, Infinity, -Infinity, -Infinity];
  for (const ring of outline) {
    for (let i = 0; i < ring.length; i += 2) {
      const [x, y] = [ring[i]!, ring[i + 1]!];
      all[0] = Math.min(all[0], x);
      all[1] = Math.min(all[1], y);
      all[2] = Math.max(all[2], x);
      all[3] = Math.max(all[3], y);
    }
  }
  return all;
}

const short = (n: number) => String(Math.round(n * 100) / 100);

/** As an SVG path. */
export function outlinePath(outline: Outline): string {
  const one = (ring: Ring) => {
    let path = '';
    for (let i = 0; i < ring.length; i += 2) path += `${i ? 'L' : 'M'}${short(ring[i]!)} ${short(ring[i + 1]!)}`;
    return `${path}z`;
  };
  return outline.map(one).join('');
}
