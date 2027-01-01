// Finds out from the shapes themselves where a part is and which way it faces.

import * as T from 'three';

export interface Frame {
  at: T.Vector3;
  /** out of the part, away from the user, and to the right */
  out: T.Vector3;
  up: T.Vector3;
  right: T.Vector3;
  size: [wide: number, high: number];
}

const flippedOne = (v: T.Vector3) => new T.Vector3(-v.x, v.y, v.z);
/** The same on the other half. */
export const mirrored = ({ at, out, up, right, size }: Frame): Frame => ({ at: flippedOne(at), out: flippedOne(out), up: flippedOne(up), right: flippedOne(right).negate(), size });

/** Where the top of a cap is and which way it faces. */
export function topOf(geometry: T.BufferGeometry, isTall: boolean, isRound: boolean, hasFlatBase = false): Frame {
  const flat = geometry.index ? geometry.toNonIndexed() : geometry;
  const p = flat.getAttribute('position') as T.BufferAttribute;
  const faces: { n: T.Vector3; area: number; points: T.Vector3[] }[] = [];
  for (let i = 0; i < p.count; i += 3) {
    const points = [0, 1, 2].map((k) => new T.Vector3().fromBufferAttribute(p, i + k));
    const n = points[1]!.clone().sub(points[0]!).cross(points[2]!.clone().sub(points[0]!));
    const area = n.length();
    if (area > 0) faces.push({ n: n.divideScalar(area), area, points });
  }
  // a thumb's cap can lean so far that a side of it faces up more than its top, but it's always thinnest through the top
  let out = isTall ? axisOf(geometry).axis : new T.Vector3(0, 1, 0);
  if (hasFlatBase) {
    // the inner keys lean so far that a side can face up more than the top does, but the flat base is always opposite it
    const areas = new Map<string, { n: T.Vector3; area: number }>();
    for (const { n, area } of faces) {
      const key = n.toArray().map((one) => Math.round(one * 20)).join();
      const one = areas.get(key) ?? { n: new T.Vector3(), area: 0 };
      one.n.addScaledVector(n, area);
      one.area += area;
      areas.set(key, one);
    }
    out = [...areas.values()].reduce((a, b) => (b.area > a.area ? b : a)).n.normalize().negate();
  }
  for (const near of isTall || hasFlatBase ? [0.85, 0.95] : [0.5, 0.85, 0.95]) {
    const sum = new T.Vector3();
    for (const { n, area } of faces) if (n.dot(out) > near) sum.addScaledVector(n, area);
    out = sum.normalize();
  }
  const top = faces.filter(({ n }) => n.dot(out) > 0.95).flatMap(({ points }) => points);
  // turned to where the top takes up the least room
  const away = new T.Vector3(0, 0, -1).projectOnPlane(out).normalize();
  let best = { area: Infinity, up: away, at: new T.Vector3(), size: [1, 1] as [number, number] };
  // something round is as it's seen from above
  for (let turn = isRound ? 0 : -45; turn < (isRound ? 1 : 45); turn += 1.5) {
    const up = away.clone().applyAxisAngle(out, (turn * Math.PI) / 180);
    const right = up.clone().cross(out).normalize();
    const [u, r, o] = [up, right, out].map((axis) => top.map((point) => point.dot(axis))) as [number[], number[], number[]];
    const [u0, u1, r0, r1] = [Math.min(...u), Math.max(...u), Math.min(...r), Math.max(...r)];
    if ((u1 - u0) * (r1 - r0) >= best.area - 0.01) continue;
    const at = up.clone().multiplyScalar((u0 + u1) / 2).addScaledVector(right, (r0 + r1) / 2).addScaledVector(out, Math.max(...o));
    best = { area: (u1 - u0) * (r1 - r0), up, at, size: [r1 - r0, u1 - u0] };
  }
  let { up, size } = best;
  if (isTall && size[0] > size[1]) {
    // a thumb's cap is read along its long side
    const right = up.clone().cross(out);
    up = right.dot(away) > 0 ? right : right.negate();
    size = [size[1], size[0]];
  }
  return { at: best.at, out, up, right: up.clone().cross(out).normalize(), size };
}

/** The outer edge of what faces `out`, in order. */
export function rimOf(geometry: T.BufferGeometry, out: T.Vector3): T.Vector3[] {
  const flat = geometry.index ? geometry.toNonIndexed() : geometry;
  const p = flat.getAttribute('position') as T.BufferAttribute;
  const nameOf = (point: T.Vector3) => point.toArray().map((one) => Math.round(one * 100)).join();
  // an edge between two such faces is there both ways round
  const edges = new Map<string, { from: string; to: string; at: T.Vector3 }>();
  for (let i = 0; i < p.count; i += 3) {
    const points = [0, 1, 2].map((k) => new T.Vector3().fromBufferAttribute(p, i + k)) as [T.Vector3, T.Vector3, T.Vector3];
    const n = points[1].clone().sub(points[0]).cross(points[2].clone().sub(points[0])).normalize();
    if (n.dot(out) < 0.3) continue;
    points.forEach((at, k) => {
      const [from, to] = [nameOf(at), nameOf(points[(k + 1) % 3]!)];
      if (from !== to && !edges.delete(`${to}|${from}`)) edges.set(`${from}|${to}`, { from, to, at });
    });
  }
  const next = new Map([...edges.values()].map((edge) => [edge.from, edge]));
  let longest: T.Vector3[] = [];
  while (next.size) {
    const rim: T.Vector3[] = [];
    for (let edge = next.values().next().value; edge; edge = next.get(edge.to)) {
      next.delete(edge.from);
      rim.push(edge.at);
    }
    if (rim.length > longest.length) longest = rim;
  }
  return longest;
}

/** A line round a rim, from this far outside it to that far, in mm. */
export function lineRound(rim: T.Vector3[], { out }: Frame, from: number, to: number): T.BufferGeometry {
  const points = rim.filter((point, i) => point.distanceTo(rim[(i + 1) % rim.length]!) > 0.05);
  const sides = points.map((point, i) => points[(i + 1) % points.length]!.clone().sub(point).cross(out).normalize());
  const rows = points.map((point, i) => {
    const [a, b] = [sides.at(i - 1)!, sides[i]!];
    const away = a.clone().add(b).normalize();
    away.divideScalar(Math.max(0.5, away.dot(b)));
    return [from, to].map((far) => point.clone().addScaledVector(away, far)) as [T.Vector3, T.Vector3];
  });
  return new T.BufferGeometry().setFromPoints(rows.flatMap(([a, b], i) => {
    const [c, d] = rows[(i + 1) % rows.length]!;
    return [a, b, c, c, b, d];
  }));
}

/** The line that a wheel turns round: where it's thinnest. */
export function axisOf(geometry: T.BufferGeometry): { at: T.Vector3; axis: T.Vector3; radius: number } {
  const p = geometry.getAttribute('position') as T.BufferAttribute;
  geometry.computeBoundingBox();
  const points = Array.from({ length: p.count }, (_, i) => new T.Vector3().fromBufferAttribute(p, i));
  let axis = new T.Vector3(0, 1, 0);
  let least = Infinity;
  const at = new T.Vector3();
  const width = (way: T.Vector3) => {
    let [low, high] = [Infinity, -Infinity];
    for (const point of points) {
      const d = point.dot(way);
      low = Math.min(low, d);
      high = Math.max(high, d);
    }
    return [low, high] as const;
  };
  const look = (centre: T.Vector3, spread: number, step: number) => {
    const a = new T.Vector3(0, 1, 0.01).cross(centre).normalize();
    const b = centre.clone().cross(a);
    for (let x = -spread; x <= spread; x += step) for (let y = -spread; y <= spread; y += step) {
      const way = centre.clone().addScaledVector(a, x).addScaledVector(b, y).normalize();
      const [low, high] = width(way);
      if (high - low < least) [least, axis] = [high - low, way];
    }
  };
  for (const start of [[0, 1, 0], [1, 0, 0], [0, 0, 1]]) look(new T.Vector3(...start), 1, 0.2);
  look(axis, 0.16, 0.04);
  look(axis, 0.03, 0.01);
  // the middle of the box round it, along three lines at right angles
  const a = new T.Vector3(0, 0.3, 1).cross(axis).normalize();
  const b = axis.clone().cross(a);
  let radius = 0;
  for (const way of [axis, a, b]) {
    const [low, high] = width(way);
    at.addScaledVector(way, (low + high) / 2);
    radius = Math.max(radius, (high - low) / 2);
  }
  if (axis.y < 0) axis.negate();
  return { at, axis, radius };
}

/** Mirrored triangles would be seen from inside. */
export function turnFaces(geometry: T.BufferGeometry) {
  for (const attribute of Object.values(geometry.attributes)) {
    const { array, itemSize } = attribute as T.BufferAttribute;
    for (let i = 0; i < array.length; i += 3 * itemSize) {
      for (let k = 0; k < itemSize; k++) {
        const [a, b] = [i + itemSize + k, i + 2 * itemSize + k];
        [array[a], array[b]] = [array[b]!, array[a]!];
      }
    }
  }
}
