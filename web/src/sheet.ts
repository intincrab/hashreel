/**
 * A contact sheet of the reel drawn in characters: six moments spread over
 * its length, each set in a brightness ramp and tinted with the picture's
 * colour. A moment is drawn when playback passes it, so the sheet fills in as
 * the reel plays; pressing one jumps there.
 */

import type { ReelConfig } from './stage';

/** Dark to light. */
const RAMP = ' .:-=+*#%@';
const SLOTS = 6;
/** Brightness at or below this counts as the reel's black. */
const BLACK = 0.05;
/** JetBrains Mono's advance is 0.6 of its size; lines are set solid. */
const ADVANCE = 0.6;
/** Ticks to wait after a frame is asked for, so its canvas has been painted. */
const SETTLE = 2;

interface Slot {
  time: number;
  frame: number;
  button: HTMLButtonElement;
  art: HTMLPreElement;
  label: HTMLSpanElement;
  filled: boolean;
}

export class Sheet {
  private readonly list: HTMLOListElement;
  private readonly onSeek: (seconds: number) => void;
  private readonly sample = document.createElement('canvas');
  private readonly sampleCtx: CanvasRenderingContext2D;
  private slots: Slot[] = [];
  private config: ReelConfig | null = null;
  private cols = 0;
  private rows = 0;
  private lastFrame = -1;
  private settle = 0;
  private current = -1;

  constructor(list: HTMLOListElement, onSeek: (seconds: number) => void) {
    this.list = list;
    this.onSeek = onSeek;
    this.sampleCtx = this.sample.getContext('2d', { willReadFrequently: true })!;
    new ResizeObserver(() => this.measure()).observe(list);
  }

  /** A new reel, or the same one redrawn after an edit: start the sheet over. */
  setReel(config: ReelConfig): void {
    this.config = config;
    const frames = Math.round(config.duration * config.fps);
    if (this.slots.length !== SLOTS) this.build();
    this.slots.forEach((slot, i) => {
      slot.time = ((i + 0.5) / SLOTS) * config.duration;
      slot.frame = Math.min(frames - 1, Math.floor(slot.time * config.fps));
      slot.label.textContent = `${slot.time.toFixed(1)} s`;
      slot.button.setAttribute('aria-label', `Jump to ${slot.time.toFixed(1)} seconds`);
    });
    this.measure();
  }

  /** Call every animation frame with the frame on screen and the reel's canvas. */
  offer(frame: number, source: HTMLCanvasElement | null): void {
    if (!this.config || !source || !source.width) return;
    if (frame !== this.lastFrame) {
      this.lastFrame = frame;
      this.settle = SETTLE;
      this.mark(frame);
      return;
    }
    if (this.settle > 0 && --this.settle === 0) {
      // Within a third of a second after a moment counts as that moment.
      const window = Math.max(2, Math.round(this.config.fps / 3));
      const slot = this.slots.find((s) => !s.filled && frame >= s.frame && frame < s.frame + window);
      if (slot) this.draw(slot, source);
    }
  }

  private build(): void {
    this.list.replaceChildren();
    this.slots = [];
    for (let i = 0; i < SLOTS; i++) {
      const li = document.createElement('li');
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'frame';
      const art = document.createElement('pre');
      art.className = 'frame__art';
      art.setAttribute('aria-hidden', 'true');
      const label = document.createElement('span');
      label.className = 'frame__time';
      button.append(art, label);
      const slot: Slot = { time: 0, frame: 0, button, art, label, filled: false };
      button.addEventListener('click', () => this.onSeek(slot.time));
      li.append(button);
      this.list.append(li);
      this.slots.push(slot);
    }
  }

  /** Fit the character grid to the slot width, then clear every moment. */
  private measure(): void {
    const first = this.slots[0];
    if (!first || !this.config) return;
    const size = parseFloat(getComputedStyle(first.art).fontSize) || 8;
    const cols = Math.max(8, Math.floor(first.art.clientWidth / (size * ADVANCE)));
    const rows = Math.max(4, Math.round(((cols * ADVANCE) * this.config.height) / this.config.width));
    this.cols = cols;
    this.rows = rows;
    // Waiting moments show a faint grid of the same size, so nothing jumps.
    const empty = Array.from({ length: rows }, () => ' .'.repeat(Math.ceil(cols / 2)).slice(0, cols)).join('\n');
    for (const slot of this.slots) {
      slot.filled = false;
      slot.art.textContent = empty;
      slot.art.classList.add('frame__art--empty');
    }
    this.lastFrame = -1;
  }

  private mark(frame: number): void {
    const frames = this.config ? Math.round(this.config.duration * this.config.fps) : 1;
    const current = Math.min(SLOTS - 1, Math.floor((frame / frames) * SLOTS));
    if (current === this.current) return;
    this.current = current;
    this.slots.forEach((slot, i) => slot.button.toggleAttribute('data-current', i === current));
  }

  private draw(slot: Slot, source: HTMLCanvasElement): void {
    const { cols, rows } = this;
    if (cols < 1 || rows < 1) return;
    this.sample.width = cols;
    this.sample.height = rows;
    this.sampleCtx.drawImage(source, 0, 0, cols, rows);
    const px = this.sampleCtx.getImageData(0, 0, cols, rows).data;

    // A mostly light picture is drawn by its dark shapes instead, so a pale
    // background reads as empty paper rather than a solid block of @.
    let total = 0;
    for (let i = 0; i < px.length; i += 4) total += 0.2126 * px[i] + 0.7152 * px[i + 1] + 0.0722 * px[i + 2];
    const invert = total / (cols * rows * 255) > 0.5;

    // Runs of one colour share a span.
    let html = '';
    for (let y = 0; y < rows; y++) {
      let run = '';
      let runColour = '';
      for (let x = 0; x < cols; x++) {
        const i = (y * cols + x) * 4;
        let r = px[i];
        let g = px[i + 1];
        let b = px[i + 2];
        const raw = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
        const lum = Math.max(0, ((invert ? 1 - raw : raw) - BLACK) / (1 - BLACK));
        const ch = RAMP[Math.min(RAMP.length - 1, Math.round(Math.pow(lum, 0.75) * (RAMP.length - 1)))];
        // Grey stays the page's text colour; colour keeps its hue at full value.
        const spread = Math.max(r, g, b) - Math.min(r, g, b);
        let colour = '';
        if (ch !== ' ' && spread > 40) {
          const lift = 255 / Math.max(r, g, b, 1);
          r = Math.round((r * lift) / 32) * 32;
          g = Math.round((g * lift) / 32) * 32;
          b = Math.round((b * lift) / 32) * 32;
          colour = `rgb(${Math.min(255, r)},${Math.min(255, g)},${Math.min(255, b)})`;
        }
        if (colour !== runColour && run) {
          html += runColour ? `<span style="color:${runColour}">${run}</span>` : run;
          run = '';
        }
        runColour = colour;
        run += ch;
      }
      html += runColour ? `<span style="color:${runColour}">${run}</span>` : run;
      if (y < rows - 1) html += '\n';
    }
    slot.art.innerHTML = html;
    slot.art.classList.remove('frame__art--empty');
    slot.filled = true;
  }
}
