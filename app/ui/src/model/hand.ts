// What the user does to the camera by hand: the wheel comes closer to what's under the pointer, and the middle button turns the
// keyboard for as long as it's held, or until it's put back if it was locked there. It goes on top of wherever the camera is by itself.

/** A turn's spring: it's back in about half a second, and goes a little past the middle. */
const [PULL, DRAG] = [170, 21];
const PER_POINT = 0.006;

const within = (least: number, value: number, most: number) => Math.max(least, Math.min(most, value));

/** Where it was locked. */
export interface Kept {
  rest: [number, number];
  wanted: { near: number; pan: [number, number] };
}

export class Hand {
  /** how much of the way to what it looks at is left: 1 is all of it */
  near = 1;
  /** what it looks at instead of the middle, in halves of the whole picture: right and up */
  pan: [number, number] = [0, 0];
  /** how far it's turned, in radians: round, and up or down */
  turn: [number, number] = [0, 0];
  isTurning = false;
  private wanted: Kept['wanted'] = { near: 1, pan: [0, 0] };
  /** where a turn goes back to: not turned at all, or where it was locked */
  private rest: Kept['rest'] = [0, 0];
  private speed: [number, number] = [0, 0];

  /** `x` and `y` are where the pointer is, from -1 to 1, right and up. What's there stays there. */
  zoom(by: number, x: number, y: number, least: number) {
    const near = within(least, this.wanted.near * Math.exp(by * 0.0015), 1);
    const nearer = this.wanted.near - near;
    // it never shows what isn't in the whole picture, so all the way back is the middle again
    const pan = [x, y].map((at, i) => within(near - 1, this.wanted.pan[i]! + at * nearer, 1 - near));
    this.wanted = { near, pan: pan as [number, number] };
  }

  drag(x: number, y: number) {
    this.isTurning = true;
    this.turn = [this.turn[0] + x * PER_POINT, this.turn[1] + y * PER_POINT];
    this.speed = [0, 0];
  }

  letGo() {
    this.isTurning = false;
    // the short way back
    const off = this.turn[0] - this.rest[0];
    this.turn[0] = this.rest[0] + Math.atan2(Math.sin(off), Math.cos(off));
  }

  /** It stays as it's turned now. */
  lock() {
    this.isTurning = false;
    this.rest = [...this.turn];
  }

  get isLocked() {
    return this.rest.some(Boolean);
  }

  /** Whether the user has it anywhere else than where it is by itself. */
  get isAway() {
    return this.isLocked || this.wanted.near < 1;
  }

  get kept(): Kept | null {
    return this.isLocked ? { rest: this.rest, wanted: this.wanted } : null;
  }

  /** All of it goes back by itself, or to where it was locked. */
  reset({ rest, wanted }: Kept = { rest: [0, 0], wanted: { near: 1, pan: [0, 0] } }) {
    this.wanted = wanted;
    this.rest = rest;
    this.letGo();
  }

  /** Goes on by some ms, and says whether there's more to come. */
  step(past: number, isAtOnce: boolean): boolean {
    const { near, pan } = this.wanted;
    const all = [near - this.near, pan[0] - this.pan[0], pan[1] - this.pan[1]];
    const isThere = isAtOnce || all.every((off) => Math.abs(off) < 0.0005);
    // all three in step, or what's under the pointer would slip away on the way
    const part = isThere ? 1 : 1 - Math.exp(-past / 60);
    this.near = isThere ? near : this.near + all[0]! * part;
    this.pan = isThere ? [...pan] : [this.pan[0] + all[1]! * part, this.pan[1] + all[2]! * part];
    if (this.isTurning) return !isThere;
    for (let left = past; left > 0; left -= 8) {
      const time = Math.min(8, left) / 1000;
      for (const i of [0, 1] as const) {
        this.speed[i] += (-PULL * (this.turn[i] - this.rest[i]) - DRAG * this.speed[i]) * time;
        this.turn[i] += this.speed[i] * time;
      }
    }
    const isBack = isAtOnce || [this.turn[0] - this.rest[0], this.turn[1] - this.rest[1], ...this.speed].every((one) => Math.abs(one) < 0.002);
    if (isBack) [this.turn, this.speed] = [[...this.rest], [0, 0]];
    return !isThere || !isBack;
  }
}
