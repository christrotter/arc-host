// The keyboard's own screen as the firmware draws it (its keymap's ui.c): 240x280, with the same rows, fonts and sparkle.

import '@fontsource/vt323';

const [WIDE, HIGH, LINE] = [240, 280, 4];
const TOP = 55;
const ROW = 36;
const PANEL = TOP + LINE + ROW + LINE;
const BOTTOM = HIGH - 10 - ROW;
const CELL = 8;
const [COLS, ROWS] = [WIDE / CELL, Math.floor((BOTTOM - LINE - PANEL) / CELL)];
/** Hues of the palette "blue/purp/red", 0 to 255 as in the firmware. */
const HUES = [170, 191, 213, 234, 0];
const SPREAD = 10;
/** One frame of it is drawn this often: half as often as on the keyboard, with twice the cells. */
export const FRAME = 66;
const CELLS = 4;

export interface ScreenShows {
  layer: string;
  isMouseLocked: boolean;
  /** scans in a second, if that's known */
  scans?: number | undefined;
}

export class Screen {
  private readonly pen: CanvasRenderingContext2D;
  /** The half with the cable shows the scan rate and the host, the other one the clock. */
  private readonly hasCable: boolean;
  private last = '';
  private next = 0;
  private hue = 0;
  private picked = 0;
  private glints: number[][] = [[], [], [], []];
  private readonly cells = new Array<string>(COLS * ROWS);

  constructor(pen: CanvasRenderingContext2D, hasCable: boolean) {
    this.pen = pen;
    this.hasCable = hasCable;
    for (let i = 0; i < this.cells.length; i++) this.cells[i] = this.colour();
    void Promise.all([document.fonts.load('24px VT323'), document.fonts.load('40px Futura')]).then(() => (this.last = ''));
  }

  private colour(): string {
    const lead = Math.random() < 0.5 ? Math.floor((this.hue * HUES.length) / 256) : Math.floor(Math.random() * HUES.length);
    if (++this.picked >= 40) (this.picked = 0), (this.hue = (this.hue + 1) % 256);
    const hue = HUES[lead]! + Math.random() * 2 * SPREAD - SPREAD;
    return `hsl(${(hue * 360) / 256} 100% ${(40 + Math.random() * 180) / 5.1}%)`;
  }

  /** Whether it has drawn anything. */
  draw(shown: ScreenShows | null, time: number, isStill: boolean): boolean {
    const now = new Date();
    const clock = [now.getHours(), now.getMinutes()].map((one) => String(one).padStart(2, '0')).join(':');
    const key = shown ? `${shown.layer} ${shown.isMouseLocked} ${shown.scans} ${clock}` : 'off';
    const isDue = !!shown && !isStill && time >= this.next;
    if (key === this.last && !isDue) return false;
    if (isDue) {
      this.next = time + FRAME;
      for (const cell of this.glints.shift()!) this.cells[cell] = this.colour();
      const fresh: number[] = [];
      for (let i = 0; i < CELLS; i++) {
        const cell = Math.floor(Math.random() * this.cells.length);
        const isGlint = Math.random() < 1 / 6;
        this.cells[cell] = isGlint ? '#ffffff' : this.colour();
        if (isGlint) fresh.push(cell);
      }
      this.glints.push(fresh);
    }
    this.last = key;
    this.paint(shown, clock);
    return true;
  }

  private paint(shown: ScreenShows | null, clock: string) {
    const { pen } = this;
    const { width, height } = pen.canvas;
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.clearRect(0, 0, width, height);
    if (!shown) return;
    // the case covers more of the glass at the top
    const scale = Math.min((width * 0.9) / WIDE, (height * 0.92) / HIGH);
    pen.setTransform(scale, 0, 0, scale, (width - WIDE * scale) / 2, (height - HIGH * scale) / 2 + height * 0.045);
    pen.save();
    pen.beginPath();
    pen.roundRect(0, 0, WIDE, HIGH, 32);
    pen.clip();
    pen.fillStyle = '#000000';
    pen.fillRect(0, 0, WIDE, HIGH);
    const text = (words: string, x: number, y: number, w: number, h: number, colour = '#ffffff', font = '24px VT323') => {
      pen.font = font;
      pen.fillStyle = colour;
      pen.textAlign = 'center';
      pen.textBaseline = 'middle';
      pen.fillText(words, x + w / 2, y + h / 2 + 1);
    };
    const fill = (x: number, y: number, w: number, h: number, colour = '#ffffff') => {
      pen.fillStyle = colour;
      pen.fillRect(x, y, w, h);
    };
    fill(0, TOP, WIDE, LINE);
    fill(0, PANEL - LINE, WIDE, LINE);
    fill(0, BOTTOM - LINE, WIDE, LINE);
    text(shown.layer.slice(0, 8), 0, 0, WIDE, TOP, '#ffffff', '40px Futura, sans-serif');
    const half = (WIDE - LINE) / 2;
    fill(half, TOP + LINE, LINE, ROW);
    if (shown.isMouseLocked) fill(0, TOP + LINE, half, ROW);
    text('MOUSE LOCK', 0, TOP + LINE, half, ROW, shown.isMouseLocked ? '#000000' : '#ffffff');
    text('DRAGSCROLL', half + LINE, TOP + LINE, half, ROW);
    this.cells.forEach((colour, i) => fill((i % COLS) * CELL, PANEL + Math.floor(i / COLS) * CELL, CELL, CELL, colour));
    if (this.hasCable) {
      fill(86, BOTTOM, LINE, ROW);
      if (shown.scans) text(String(shown.scans), 0, BOTTOM, 86, ROW);
      fill(90, BOTTOM, WIDE - 90, ROW, '#1fc800');
      text('APPSENSE', 90, BOTTOM, WIDE - 90, ROW, '#000000');
    } else {
      pen.font = "700 70px 'Avenir Next', sans-serif";
      pen.lineJoin = 'round';
      pen.lineWidth = 6;
      pen.strokeStyle = '#000000';
      const middle = PANEL + (ROWS * CELL) / 2 + 2;
      // equal cells, so that the time doesn't shift
      [...clock].forEach((one, i) => {
        const x = WIDE / 2 + [-86, -37, 0, 37, 86][i]!;
        pen.strokeText(one, x, middle);
        pen.fillStyle = '#ffffff';
        pen.fillText(one, x, middle);
      });
    }
    pen.restore();
  }
}
