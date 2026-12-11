/**
 * The band of characters at the top of the page. Each cell shows one
 * character of the link, in order, and takes its light and colour from the
 * reel at that spot: the picture is drawn with the text that carries it.
 */

const CELL_W = 5;
const CELL_H = 8;
const FONT = `600 8px 'JetBrains Mono Variable', ui-monospace, Menlo, monospace`;
/** Fewest redraws a second while playing; the reel itself sets the most. */
const MIN_GAP_MS = 1000 / 15;
/** Light every cell gets, so the whole link reads faintly in the dark. */
const FLOOR = 0.09;
/** Brightness at or below this counts as the reel's black. */
const BLACK = 0.08;

export class Sky {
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

  /** The reel moved on a frame, so the band owes a redraw. */
  touch(): void {
    this.owed = 3;
  }

  /** Redraws from the reel's canvas if it owes one; call it every animation frame. */
  draw(source: HTMLCanvasElement | null): void {
    const now = performance.now();
    if (!source || !this.visible || !this.cols || !source.width || this.owed <= 0) return;
    if (now - this.lastDraw < MIN_GAP_MS) return;
    this.lastDraw = now;
    this.owed--;

    // The reel sits in the top of the band, above the fade, centred across it.
    const rows = this.rows;
    const top = 2;
    const reelRows = Math.max(1, Math.round(rows * 0.68));
    const reelCols = Math.round(((reelRows * CELL_H) / CELL_W) * (source.width / source.height));
    if (!(reelCols > 0 && reelCols <= this.cols * 4 && reelRows > 0)) return;
    const left = Math.round((this.cols - reelCols) / 2);

    this.sample.width = reelCols;
    this.sample.height = reelRows;
    this.sampleCtx.drawImage(source, 0, 0, reelCols, reelRows);
    const px = this.sampleCtx.getImageData(0, 0, reelCols, reelRows).data;

    const ctx = this.ctx;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.clearRect(0, 0, this.cols * CELL_W, rows * CELL_H);
    ctx.font = FONT;
    ctx.textBaseline = 'top';

    const text = this.text;
    const n = text.length;
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < this.cols; x++) {
        const ch = text[(y * this.cols + x) % n];
        const sx = x - left;
        const sy = y - top;
        let r = 160;
        let g = 160;
        let b = 160;
        let light = FLOOR;
        if (sx >= 0 && sx < reelCols && sy >= 0 && sy < reelRows) {
          const i = (sy * reelCols + sx) * 4;
          r = px[i];
          g = px[i + 1];
          b = px[i + 2];
          // Reels rarely use true black; treat their darkest greys as the floor.
          const lum = Math.max(0, ((0.2126 * r + 0.7152 * g + 0.0722 * b) / 255 - BLACK) / (1 - BLACK));
          light = FLOOR + (1 - FLOOR) * Math.pow(lum, 0.6);
          // Keep the hue, lift the value, so dark colours still read as colour.
          const top = Math.max(r, g, b, 1);
          const lift = Math.min(255 / top, 3);
          r = Math.min(255, r * lift);
          g = Math.min(255, g * lift);
          b = Math.min(255, b * lift);
          if (lum < 0.03) r = g = b = 160;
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
