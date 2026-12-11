/**
 * Fills the empty bars around the reel with the link's own characters, in
 * order, lit by a soft reflection of the picture across its nearest edge and
 * fading with distance: the reel spills light made of the text that carries it.
 */

const CELL_W = 6;
const CELL_H = 10;
const FONT = `600 9px 'JetBrains Mono Variable', ui-monospace, Menlo, monospace`;
/** Fewest redraws a second while playing; the reel itself sets the most. */
const MIN_GAP_MS = 1000 / 20;
/** Light every cell gets, so the whole link reads faintly in the dark. */
const FLOOR = 0.05;
/** Cells over which the edge light falls to about a third. */
const REACH = 10;
/** How far into the picture the reflection reaches, per cell out. */
const MIRROR = 2.5;
/** Picture cells averaged into one light source. */
const BLOCK = 2;
/** Averages are dimmer than the strokes in them; this brings them back up. */
const GAIN = 1.6;
/** Brightness at or below this counts as the reel's black. */
const BLACK = 0.05;

export class Glow {
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly sample = document.createElement('canvas');
  private readonly sampleCtx: CanvasRenderingContext2D;
  private text = '#';
  private cols = 0;
  private rows = 0;
  private dpr = 1;
  private visible = true;
  private lastDraw = 0;
  /** Draws still owed: the reel's canvas updates a moment after a frame is asked for. */
  private owed = 3;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d')!;
    this.sampleCtx = this.sample.getContext('2d', { willReadFrequently: true })!;
    new ResizeObserver(() => this.resize()).observe(canvas);
    new IntersectionObserver(([entry]) => (this.visible = entry.isIntersecting)).observe(canvas);
    this.resize();
  }

  /** The characters to draw with: the link's own fragment. */
  setText(text: string): void {
    this.text = text || '#';
    this.touch();
  }

  /** The reel moved on a frame, or its box moved, so the glow owes a redraw. */
  touch(): void {
    this.owed = 3;
  }

  /** Redraws from the reel's canvas if it owes one; call it every animation frame. */
  draw(source: HTMLCanvasElement | null): void {
    if (!source || !this.visible || !this.cols || !source.width || this.owed <= 0) return;
    const now = performance.now();
    if (now - this.lastDraw < MIN_GAP_MS) return;
    this.lastDraw = now;
    this.owed--;

    // Where the picture sits, in cells.
    const box = this.canvas.getBoundingClientRect();
    const pic = source.getBoundingClientRect();
    const x0 = Math.round((pic.left - box.left) / CELL_W);
    const y0 = Math.round((pic.top - box.top) / CELL_H);
    const x1 = Math.round((pic.right - box.left) / CELL_W);
    const y1 = Math.round((pic.bottom - box.top) / CELL_H);
    const picCols = x1 - x0;
    const picRows = y1 - y0;
    if (picCols < 1 || picRows < 1 || picCols > this.cols * 2 || picRows > this.rows * 2) return;

    // Coarse blocks soften the reflection.
    const sw = Math.max(1, Math.ceil(picCols / BLOCK));
    const sh = Math.max(1, Math.ceil(picRows / BLOCK));
    this.sample.width = sw;
    this.sample.height = sh;
    this.sampleCtx.drawImage(source, 0, 0, sw, sh);
    const px = this.sampleCtx.getImageData(0, 0, sw, sh).data;

    const ctx = this.ctx;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.clearRect(0, 0, this.cols * CELL_W, this.rows * CELL_H);
    ctx.font = FONT;
    ctx.textBaseline = 'top';

    const text = this.text;
    const n = text.length;
    let k = 0;
    for (let y = 0; y < this.rows; y++) {
      for (let x = 0; x < this.cols; x++) {
        const inside = x >= x0 && x < x1 && y >= y0 && y < y1;
        if (inside) continue; // the picture covers these
        const ch = text[k++ % n];
        // Reflect the cell into the picture across the nearest edge, stretched,
        // so the border shows what is just inside the frame, like a glossy bezel.
        const mx = x < x0 ? x0 + (x0 - x) * MIRROR : x >= x1 ? x1 - 1 - (x - x1 + 1) * MIRROR : x;
        const my = y < y0 ? y0 + (y0 - y) * MIRROR : y >= y1 ? y1 - 1 - (y - y1 + 1) * MIRROR : y;
        const cx = Math.min(Math.max(mx, x0), x1 - 1);
        const cy = Math.min(Math.max(my, y0), y1 - 1);
        const dx = x < x0 ? x0 - x : x >= x1 ? x - x1 + 1 : 0;
        const dy = y < y0 ? y0 - y : y >= y1 ? y - y1 + 1 : 0;
        const dist = Math.hypot(dx * CELL_W, dy * CELL_H) / CELL_H;
        const i = (Math.min(sh - 1, ((cy - y0) / BLOCK) | 0) * sw + Math.min(sw - 1, ((cx - x0) / BLOCK) | 0)) * 4;
        let r = px[i];
        let g = px[i + 1];
        let b = px[i + 2];
        const lum = Math.max(0, ((0.2126 * r + 0.7152 * g + 0.0722 * b) / 255 - BLACK) / (1 - BLACK));
        const light = FLOOR + 0.9 * Math.min(1, Math.pow(lum * GAIN, 0.6)) * Math.exp(-dist / REACH);
        if (lum < 0.02) {
          r = g = b = 150;
        } else {
          // Keep the hue, lift the value, so dark colours still read as colour.
          const lift = Math.min(255 / Math.max(r, g, b, 1), 3);
          r = Math.min(255, r * lift);
          g = Math.min(255, g * lift);
          b = Math.min(255, b * lift);
        }
        ctx.globalAlpha = light;
        ctx.fillStyle = `rgb(${r | 0},${g | 0},${b | 0})`;
        ctx.fillText(ch, x * CELL_W, y * CELL_H);
      }
    }
    ctx.globalAlpha = 1;
  }

  private resize(): void {
    const box = this.canvas.getBoundingClientRect();
    this.dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.cols = Math.ceil(box.width / CELL_W);
    this.rows = Math.ceil(box.height / CELL_H);
    this.canvas.width = Math.round(box.width * this.dpr);
    this.canvas.height = Math.round(box.height * this.dpr);
    this.lastDraw = 0;
    this.touch();
  }
}
