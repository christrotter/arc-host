// A board's shapes at some size, from its device file (`devices/`). Nothing here depends on the layer or the theme's
// colours: each shape has a name, and the style sheet and the part's led give it its colour.

import {
  type Bounds, type Matrix, type Outline, type Point,
  bounds, box, circle, mapPoint, mapped, outlinePath, placed, roundBox, roundPolygon, sector,
} from './outline.ts';
import { commonRuns, fillRuns, hatchRuns, runsPath, strokeRuns, zigzagRuns } from './pixels.ts';

export type Side = 'left' | 'right';
type Four = [number, number, number, number];
type Direction = 'up' | 'right' | 'down' | 'left' | 'press';

/** A board as its file has it, in the pixels of the photo that it was measured from. The left half mirrors the right. */
export interface Device {
  title: string;
  /** what's shown of the right half: left, top, right, bottom */
  extent: number[];
  /** between the halves */
  gap: number;
  titleBar: number;
  case: Case;
  /** from back to front */
  parts: DevicePart[];
}

interface Disc {
  at: number[];
  radius: number;
}

interface Case {
  shell?: number[][];
  face?: number[][];
  wing?: number[][];
  housing?: Disc;
  bowl?: Disc;
  /** from front to back */
  fins?: { at: number[]; size: number[]; rot: number }[];
  display?: number[];
  trackball?: Disc;
  dpad?: Disc & { press: number };
  plate?: number[];
  rails?: number[][];
  posts?: number[][];
}

export type Kind = 'panel' | 'ring' | 'key' | 'thumb' | 'paddle' | 'dpad' | 'wheel' | 'main' | 'secondary' | 'side';

interface DevicePart {
  /** what the left one and the right one are called */
  names: string[];
  kind: string;
  at?: number[];
  size?: number[];
  rot?: number;
  radii?: number[];
  arc?: number[];
  direction?: string;
  rect?: number[];
  hit?: number[];
}

/** Something that has a name for the style sheet, and an SVG path. */
export interface Shape {
  name: string;
  path: string;
}

/** Where a legend goes: a box in the matrix's own units. */
export interface TextPlace {
  matrix: Matrix;
  x: number;
  y: number;
  width: number;
  height: number;
  /** the most that it can be */
  size: number;
}

/** What a led lights. */
export interface Light {
  /** a bar on a cap, everything, or an arrow */
  way: 'bar' | 'whole' | 'arrow';
  path: string;
  glow: string | null;
  /** an encoder's ridges, darker */
  ridges: string | null;
  /** what's drawn over it for a colour that's the layer below's: lines, or without a grid all of it, for a pattern */
  hatch: () => string;
}

export interface PartShapes {
  name: string;
  kind: Kind;
  side: Side;
  /** what can be clicked beside the shapes, or null */
  hit: string | null;
  body: string;
  face: string | null;
  edge: string;
  light: Light | null;
  text: TextPlace | null;
  /** signs in its corners and along its bottom */
  notch: () => string;
  dot: () => string;
  squiggle: () => string;
  /** what it takes up, and what a popover points at */
  bounds: Bounds;
  anchor: Bounds;
}

export interface BallShapes {
  side: Side;
  body: string;
  shine: string;
  edge: string;
  cap: string;
  capEdge: string;
  anchor: Bounds;
}

export interface Geometry {
  /** in units: art pixels, or points without them */
  width: number;
  height: number;
  /** points in a unit */
  unit: number;
  isPixels: boolean;
  /** the title bar's height */
  bar: number;
  /** between the lines of a smooth board's hatch */
  hatch: number;
  /** the case, from back to front */
  case: Shape[];
  /** where a theme's trim goes: before which of the case's shapes, from the device's numbers to a half, and what cuts it off */
  trim: { before: number; halves: string[]; clip: string } | null;
  /** what's lit in a layer's colour, on both halves: the fins from front to back, and the pedals' posts */
  fins: { body: string; edge: string }[];
  posts: { light: string; glow: string } | null;
  balls: BallShapes[];
  parts: PartShapes[];
}

/** How many of the device's own pixels an art pixel covers on the keyboard. */
const ART = 6;
/** Between the lines over a colour that's the layer below's, in the device's pixels. */
const HATCH = 10;
/** The pedals' panel's width next to the keyboard's. */
export const PEDALS_SHARE = 0.6;

const DIRECTIONS: Direction[] = ['up', 'right', 'down', 'left', 'press'];

/** Both halves and the title bar, in the device's own pixels. */
export function sizeOf({ extent, gap, titleBar }: Device): [width: number, height: number] {
  const [left, top, right, bottom] = extent as Four;
  return [2 * (right - left) + gap, bottom - top + titleBar];
}

/** An art pixel in points, for a keyboard that's this wide: always a whole number of the screen's pixels. */
export function artPixel(keyboard: Device, width: number, perPoint: number): number {
  return Math.max(1, Math.round((ART * width * perPoint) / sizeOf(keyboard)[0])) / perPoint;
}

function once<T>(make: () => T): () => T {
  let made: { value: T } | null = null;
  return () => (made ??= { value: make() }).value;
}

/**
 * The shapes of a board that's `width` points wide, on a grid of art pixels or, without one, smooth. `legend` is how big
 * its legends get, in points.
 */
export function geometry(device: Device, width: number, art: number | null, legend: number): Geometry {
  const [extentLeft, extentTop, extentRight, extentBottom] = device.extent as Four;
  const half = extentRight - extentLeft;
  const [fullWidth, fullHeight] = sizeOf(device);
  const unit = art ?? 1;
  const perDevice = width / fullWidth;
  /** the device's pixels to units */
  const scale = perDevice / unit;
  const size = { width: Math.ceil(width / unit), height: Math.ceil(Math.round(fullHeight * perDevice) / unit) };
  const all: Bounds = [0, 0, size.width, size.height];

  const place = ([x, y]: number[], side: Side): Point => {
    const across = x! - extentLeft;
    const at = side === 'left' ? half - across : half + device.gap + across;
    return [at * scale, (device.titleBar + y! - extentTop) * scale];
  };
  const fill = (outline: Outline, clip = all) => (art ? runsPath(fillRuns(outline, clip)) : outlinePath(outline));
  const line = (outline: Outline, clip = all) => (art ? runsPath(strokeRuns(outline, clip)) : outlinePath(outline));
  const hatch = (outline: Outline) =>
    once(() => (art ? runsPath(hatchRuns(fillRuns(outline, all), HATCH * scale)) : outlinePath(outline)));
  const both = (draw: (side: Side) => string) => draw('left') + draw('right');

  // ---- the case, a half at a time, each cut off at its own edges
  const clipOf = (side: Side): Bounds => {
    const [a, b] = [place([extentLeft, extentTop], side), place([extentRight, extentBottom], side)];
    return [
      Math.max(0, Math.round(Math.min(a[0], b[0]))),
      Math.max(0, Math.round(a[1])),
      Math.min(size.width, Math.round(Math.max(a[0], b[0]))),
      Math.min(size.height, Math.round(b[1])),
    ];
  };
  const clips = { left: clipOf('left'), right: clipOf('right') };
  const polygon = (corners: number[][], radius: number) => (side: Side) =>
    roundPolygon(corners.map((corner) => place(corner, side)), radius * scale);
  const disc = ({ at, radius }: Disc) => (side: Side) => circle(...place(at, side), radius * scale);
  const rect = ([x, y, w, h]: number[], radius: number) => (side: Side) => {
    const [a, b] = [place([x!, y!], side), place([x! + w!, y! + h!], side)];
    return roundBox(Math.min(a[0], b[0]), a[1], Math.abs(b[0] - a[0]), b[1] - a[1], radius * scale);
  };
  const shapes: Shape[] = [];
  const cased = (name: string, outline: (side: Side) => Outline, edge?: string) => {
    shapes.push({ name, path: both((side) => fill(outline(side), clips[side])) });
    if (edge) shapes.push({ name: `line ${edge}`, path: both((side) => line(outline(side), clips[side])) });
  };
  const parts = device.case;
  let trim: Geometry['trim'] = null;
  const trimmed = (outline: (side: Side) => Outline) => {
    const down = (device.titleBar - extentTop) * scale;
    const halves = [[-scale, half + extentLeft], [scale, half + device.gap - extentLeft]].map(([across, from]) =>
      `matrix(${across} 0 0 ${scale} ${from! * scale} ${down})`);
    if (!art) trim = { before: shapes.length, halves, clip: both((side) => outlinePath(outline(side))) };
  };
  if (parts.wing) cased('under', polygon(parts.wing, 40), 'under-edge');
  if (parts.housing) cased('under', disc(parts.housing), 'under-edge');
  if (parts.shell) {
    cased('shell', polygon(parts.shell, 60), 'shell-edge');
    trimmed(polygon(parts.shell, 60));
  }
  if (parts.face) cased('face-plate', polygon(parts.face, 24));
  if (parts.bowl) cased('face-plate', disc(parts.bowl));
  if (parts.display) {
    const [, , glass] = parts.display;
    cased('glass', rect(parts.display, 0.18 * glass!), 'plain-edge');
  }
  parts.rails?.forEach((rail) => cased('under', rect(rail, 60), 'under-edge'));
  if (parts.plate) {
    cased('shell', rect(parts.plate, 20), 'shell-edge');
    trimmed(rect(parts.plate, 20));
    for (const { kind, rect: button } of device.parts) {
      if (kind === 'side' || !button) continue;
      const [x, y, w, h] = button as Four;
      cased('well', rect([x - 14, y - 14, w + 28, h + 28], 34));
    }
  }
  parts.posts?.forEach((post) => cased('post', rect(post, 22), 'shell-edge'));

  /** The box of a part that can be turned, in the device's pixels round its middle. */
  const turned = (at: number[], degrees: number, side: Side) =>
    placed(...place(at, side), side === 'left' ? -degrees : degrees, scale);
  const fins = (parts.fins ?? []).map(({ at, size: [w, h], rot }) => {
    const outline = (side: Side) => mapped(roundBox(-w! / 2, -h! / 2, w!, h!, 22), turned(at, rot, side));
    return { body: both((side) => fill(outline(side), clips[side])), edge: both((side) => line(outline(side), clips[side])) };
  });
  const glow = ([x, y, w]: number[], out: number, up: number, radius: number) =>
    both((side) => fill(rect([x! + 10 - out, y! - 8 - up, w! - 20 + 2 * out, 14 + 2 * up], radius)(side), clips[side]));
  const posts = parts.posts && {
    light: parts.posts.map((post) => glow(post, 0, 0, 5)).join(''),
    glow: parts.posts.map((post) => glow(post, 6, 5, 8)).join(''),
  };

  const sides: Side[] = ['left', 'right'];
  const balls = sides.flatMap((side): BallShapes[] => {
    const { trackball, dpad } = parts;
    if (!trackball || !dpad) return [];
    const [x, y] = place(trackball.at, side);
    const r = trackball.radius * scale;
    const ball = circle(x, y, r);
    const cap = disc(dpad)(side);
    const shine = circle(x + (side === 'left' ? 0.3 : -0.3) * r, y + 0.45 * r, 0.28 * r);
    return [{
      side, body: fill(ball), shine: fill(shine), edge: line(ball), cap: fill(cap), capEdge: line(cap), anchor: bounds(ball),
    }];
  });

  // ---- the parts
  const make = (part: DevicePart, side: Side): PartShapes => {
    const kind = part.kind as Kind;
    const name = part.names[side === 'left' ? 0 : 1]!;
    const base = { name, kind, side, hit: null, face: null, light: null, text: null };
    /** the signs that a part can have, by the middle of its box and the box's size */
    const signs = (matrix: Matrix, w: number, h: number) => {
      const point = 4 / perDevice;
      const own = (outline: Outline) => mapped(outline, matrix);
      const [left, top] = [-w / 2, -h / 2];
      const cut = Math.min(30, w / 2);
      return {
        notch: once(() => fill(own([[left + 4, top + 4, left + 4 + cut, top + 4, left + 4, top + 4 + cut]]))),
        dot: once(() => {
          const at = box(w / 2 - 2.5 * point, top + point, 1.5 * point, 1.5 * point);
          return fill(own(art ? at : circle(w / 2 - 1.8 * point, top + 1.8 * point, 0.8 * point)));
        }),
        squiggle: once(() => {
          const [long, y] = [Math.min(5.5 * point, w * 0.6), h / 2 - 1.1 * point];
          if (!art) return fill(own(wave(long, y, point)));
          return runsPath(zigzagRuns(mapPoint(matrix, -long / 2, y), mapPoint(matrix, long / 2, y)));
        }),
      };
    };
    const made = (own: Partial<PartShapes>, outline: Outline, matrix: Matrix, w: number, h: number, anchor?: Bounds): PartShapes => ({
      ...base, body: fill(outline), edge: line(outline), ...signs(matrix, w, h),
      bounds: bounds(outline), anchor: anchor ?? bounds(outline), ...own,
    });
    /** a bar with a glow round it */
    const bar = (outline: Outline, round: Outline): Light => ({
      way: 'bar', path: fill(outline), glow: fill(round), ridges: null, hatch: hatch(outline),
    });

    if (kind === 'ring') {
      const [x, y] = place(part.at!, side);
      const [inner, outer] = part.radii as Point;
      const [from, to] = side === 'left' ? [180 - part.arc![1]!, 180 - part.arc![0]!] : (part.arc as Point);
      const outline = sector(x, y, outer * scale, inner * scale, from, to);
      const middle = y + ((inner + outer) / 2) * scale;
      const anchor: Bounds = [x - 20 / unit, middle - 10 / unit, x + 20 / unit, middle + 10 / unit];
      const light: Light = { way: 'whole', path: fill(outline), glow: null, ridges: null, hatch: hatch(outline) };
      // its signs are in the middle of its bottom, along it
      const matrix = placed(x, middle, 0, scale);
      return made({ light }, outline, matrix, 150, outer - inner, anchor);
    }
    if (kind === 'dpad') {
      const { at, radius, press } = parts.dpad!;
      const [x, y] = place(at, side);
      const direction = DIRECTIONS.indexOf(part.direction as Direction);
      if (direction === 4) {
        return made({}, circle(x, y, press * scale), placed(x, y, 0, scale), 2 * press, 2 * press);
      }
      const middle = [270, 0, 90, 180][direction]!;
      const [dx, dy] = [[0, -1], [1, 0], [0, 1], [-1, 0]][direction] as Point;
      const [tip, foot, wide] = [64 * scale, 40 * scale, 18 * scale];
      const quarter = sector(x, y, radius * scale, (press + 2 / perDevice) * scale, middle - 43, middle + 43);
      const arrow: Outline = [[
        x + dx * tip, y + dy * tip,
        x + dx * foot - dy * wide, y + dy * foot + dx * wide,
        x + dx * foot + dy * wide, y + dy * foot - dx * wide,
      ]];
      const light: Light = { way: 'arrow', path: fill(arrow), glow: null, ridges: null, hatch: hatch(arrow) };
      const away = ((radius + press) / 2) * scale;
      const matrix = placed(x + dx * away, y + dy * away, 0, scale);
      return made({ light, hit: fill(quarter), body: fill(arrow) }, quarter, matrix, 40, 40);
    }
    if (part.rect) {
      const [x, y, w, h] = part.rect as Four;
      const outline = rect(part.rect, kind === 'side' ? 8 : 26)(side);
      const [mx, my] = place([x + w / 2, y + h / 2], side);
      const matrix = placed(mx, my, 0, scale);
      if (kind !== 'side') {
        const face = mapped(roundBox(-w / 2 + 11, -h / 2 + 11, w - 22, h - 24, 14), matrix);
        const top = -h / 2 + 20;
        const light = bar(
          mapped(roundBox(-36, top, 72, 12, 3), matrix),
          mapped(roundBox(-42, top - 5, 84, 22, 6), matrix),
        );
        const text = { matrix, x: -w / 2 + 8, y: -h / 2 + 38, width: w - 16, height: h - 46, size: legend / perDevice };
        return made({ face: fill(face), light, text }, outline, matrix, w, h);
      }
      // a narrow cap on the rail's inner face: its led is along it, and its legend on the rail next to it
      const strip = (out: number, radius: number) =>
        mapped(roundBox(-w * 0.2 - out, -h / 2 + 24 - out, w * 0.4 + 2 * out, h - 48 + 2 * out, radius), matrix);
      const [hx, hy, hw, hh] = part.hit as Four;
      const isBefore = x - hx > hx + hw - (x + w);
      const rail: Four = isBefore ? [hx, hy, x - hx, hh] : [x + w, hy, hx + hw - (x + w), hh];
      const [rx, ry] = place([rail[0] + rail[2] / 2, rail[1] + rail[3] / 2], side);
      const onRail = placed(rx, ry, 0, scale);
      const text = {
        matrix: onRail, x: -rail[2] / 2 + 10, y: -rail[3] / 2 + 10, width: rail[2] - 20, height: rail[3] - 20,
        size: legend / perDevice,
      };
      const whole = rect(part.hit!, 8)(side);
      return {
        ...made({ hit: fill(whole), light: bar(strip(0, 2), strip(5, 4)), text }, outline, onRail, rail[2], rail[3], bounds(whole)),
        bounds: bounds(whole),
      };
    }

    const [w, h] = part.size as Point;
    const matrix = turned(part.at!, part.rot ?? 0, side);
    const isWheel = kind === 'wheel' || kind === 'panel';
    const outline = mapped(roundBox(-w / 2, -h / 2, w, h, isWheel ? w / 2 : 10), matrix);
    if (isWheel) {
      const ridges: Outline = [];
      for (let y = -h / 2 + 12; y < h / 2; y += 24) ridges.push(...mapped(box(-w / 2 + 2, y, w - 4, 5), matrix));
      const cut = () => (art ? runsPath(commonRuns(fillRuns(ridges, all), fillRuns(outline, all))) : outlinePath(ridges));
      const light: Light = {
        way: 'whole', path: fill(outline), glow: null, ridges: kind === 'wheel' ? cut() : null, hatch: hatch(outline),
      };
      // along the wheel, read from the bottom up
      const [x, y] = mapPoint(matrix, 0, 0);
      const along = placed(x, y, (side === 'left' ? -1 : 1) * (part.rot ?? 0) - 90, scale);
      const text = { matrix: along, x: -h / 2, y: -w / 2, width: h, height: w, size: legend / perDevice };
      return made({ light, text: kind === 'wheel' ? text : null }, outline, matrix, w, h);
    }
    const face = fill(mapped(roundBox(-w / 2 + 11, -h / 2 + 11, w - 22, h - 24, 8), matrix));
    const isTall = h > 60;
    const [top, long] = [-h / 2 + 15, w / 2];
    const light = isTall
      ? bar(
          mapped(roundBox(-long / 2, top, long, 12, 3), matrix),
          mapped(roundBox(-long / 2 - 6, top - 5, long + 12, 22, 6), matrix),
        )
      : null;
    const above = isTall ? 30 : 3;
    const text = {
      matrix, x: -w / 2 + 5, y: -h / 2 + above, width: w - 10, height: h - above - 6, size: legend / perDevice,
    };
    return made({ face, light, text }, outline, matrix, w, h);
  };

  return {
    ...size,
    unit,
    isPixels: art !== null,
    bar: Math.ceil(device.titleBar * scale - 0.02),
    hatch: HATCH * scale,
    case: shapes,
    trim,
    fins,
    posts: posts ?? null,
    balls,
    parts: device.parts.flatMap((part) => sides.map((side) => make(part, side))),
  };
}

/** A tilde with more waves, for a haptic: `y` is the line it waves round, and `point` four points on the screen. */
function wave(width: number, y: number, point: number): Outline {
  const [steps, waves, thick] = [36, width < 4 * point ? 2 : 3, 0.2 * point];
  const at = (i: number): Point => {
    const along = i / steps;
    return [(along - 0.5) * width, y + 0.5 * point * Math.sin(along * waves * 2 * Math.PI)];
  };
  const ring: number[] = [];
  for (let i = 0; i <= steps; i++) ring.push(at(i)[0], at(i)[1] - thick);
  for (let i = steps; i >= 0; i--) ring.push(at(i)[0], at(i)[1] + thick);
  return [ring];
}
