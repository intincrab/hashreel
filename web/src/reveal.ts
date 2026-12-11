// The Reveal panel: drop any copy of a hashreel video to get its code back
// and see whether every frame is still what that code draws.
import type { FromReveal, Revealed, Span, Verdict } from './reveal-protocol';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

export type RevealHooks = {
  /** The panel opened or closed. */
  onActive(active: boolean): void;
  /** Load the recovered source into the editor. */
  onOpen(source: string): void;
};

const pct = (v: number) => `${Math.round(v * 100)}%`;
const secs = (frame: number, fps: number) => (frame / fps).toFixed(2);

export class Reveal {
  private worker: Worker | null = null;
  private job = 0;
  private revealed: Revealed | null = null;
  private fps = 30;
  private url = '';

  private panel = $<HTMLElement>('reveal');
  private title = $<HTMLElement>('reveal-title');
  private video = $<HTMLVideoElement>('reveal-video');
  private heat = $<HTMLCanvasElement>('reveal-heat');
  private media = $<HTMLDivElement>('reveal-media');
  private timeline = $<HTMLDivElement>('reveal-timeline');
  private readStep = $<HTMLLIElement>('reveal-read');
  private proofStep = $<HTMLLIElement>('reveal-proof');
  private verdictEl = $<HTMLDivElement>('reveal-verdict');
  private openBtn = $<HTMLButtonElement>('reveal-open');

  constructor(private hooks: RevealHooks) {
    $('reveal-close').addEventListener('click', () => this.close());
    this.openBtn.addEventListener('click', () => {
      if (!this.revealed) return;
      this.hooks.onOpen(this.revealed.source);
      this.close();
    });
    this.video.addEventListener('timeupdate', () => this.drawPlayhead());
  }

  get active(): boolean {
    return !this.panel.hidden;
  }

  start(file: File) {
    this.reset();
    this.panel.hidden = false;
    this.hooks.onActive(true);
    this.title.textContent = file.name;
    this.url = URL.createObjectURL(file);
    this.video.src = this.url;
    this.video.addEventListener(
      'loadedmetadata',
      () => {
        this.media.style.setProperty('--ratio', String(this.video.videoWidth / this.video.videoHeight));
        void this.video.play().catch(() => {});
      },
      { once: true },
    );
    this.step(this.readStep, 'busy', 'Decoding every frame and listening for the grain…');
    this.worker ??= new Worker(new URL('./reveal.worker.ts', import.meta.url), { type: 'module' });
    this.worker.onmessage = (event: MessageEvent<FromReveal>) => this.handle(event.data);
    this.worker.postMessage({ type: 'start', job: ++this.job, file });
  }

  close() {
    // A job can't be interrupted mid-frame; a fresh worker is cheaper.
    this.worker?.terminate();
    this.worker = null;
    this.reset();
    this.panel.hidden = true;
    this.hooks.onActive(false);
  }

  private reset() {
    this.revealed = null;
    this.video.pause();
    this.video.removeAttribute('src');
    this.video.load();
    if (this.url) URL.revokeObjectURL(this.url);
    this.url = '';
    this.openBtn.disabled = true;
    this.verdictEl.hidden = true;
    this.verdictEl.replaceChildren();
    this.timeline.replaceChildren();
    this.timeline.hidden = true;
    this.heat.getContext('2d')?.clearRect(0, 0, this.heat.width, this.heat.height);
    this.step(this.readStep, 'idle', '');
    this.step(this.proofStep, 'idle', '');
  }

  private step(el: HTMLLIElement, state: 'idle' | 'busy' | 'done' | 'failed', detail: string, progress = 0) {
    el.dataset.state = state;
    (el.querySelector('.detail') as HTMLElement).textContent = detail;
    (el.querySelector('.meter') as HTMLElement).style.setProperty('--progress', String(progress));
  }

  private handle(msg: FromReveal) {
    if (msg.job !== this.job) return;
    switch (msg.type) {
      case 'progress':
        if (msg.phase === 'read') {
          this.step(this.readStep, 'busy', `Decoding every frame and listening for the grain… ${pct(msg.progress)}`, msg.progress);
        } else {
          this.step(this.proofStep, 'busy', `Re-rendering each frame from the code and comparing… ${pct(msg.progress)}`, msg.progress);
        }
        break;
      case 'revealed': {
        const r = msg.revealed;
        this.revealed = r;
        this.fps = msg.fps;
        this.openBtn.disabled = false;
        const chars = r.source.length.toLocaleString('en');
        this.step(
          this.readStep,
          'done',
          `Found ${chars} characters of code in the grain of ${r.matched} of ${r.frames} frames (${r.packets} packets, all checksums good).`,
          1,
        );
        this.step(this.proofStep, 'busy', 'Re-rendering each frame from the code and comparing…');
        break;
      }
      case 'verdict':
        this.showVerdict(msg.verdict);
        break;
      case 'failed':
        if (msg.phase === 'read') {
          this.step(this.readStep, 'failed', msg.message);
          this.step(this.proofStep, 'idle', 'Needs the code first.');
        } else {
          this.step(this.proofStep, 'failed', msg.message);
        }
        break;
    }
  }

  private showVerdict(v: Verdict) {
    const edits = v.spans.filter((s) => s.edited);
    const faint = v.spans.filter((s) => !s.edited);
    const editedFrames = edits.reduce((n, s) => n + s.last - s.first + 1, 0);
    this.step(
      this.proofStep,
      'done',
      `Compared ${v.frames} frames. The typical difference is ${v.noise.toFixed(1)} levels of 255, from compression.`,
      1,
    );
    this.verdictEl.hidden = false;
    this.verdictEl.dataset.authentic = String(v.authentic);
    const head = document.createElement('p');
    head.className = 'verdict-head';
    head.textContent = v.authentic
      ? 'Untouched: every frame is what this code draws.'
      : `Edited: ${editedFrames} of ${v.frames} frames are not what this code draws.`;
    this.verdictEl.append(head);
    if (edits.length) {
      const list = document.createElement('ul');
      list.className = 'verdict-spans';
      for (const s of edits) list.append(this.spanItem(s));
      this.verdictEl.append(list);
    }
    if (faint.length) {
      const note = document.createElement('p');
      note.className = 'verdict-note';
      const worst = Math.max(...faint.map((s) => s.peak));
      note.textContent = `${faint.length} brief, faint difference${faint.length === 1 ? '' : 's'} (up to ${worst.toFixed(0)} levels) look${faint.length === 1 ? 's' : ''} like compression, not editing.`;
      this.verdictEl.append(note);
    }
    this.drawHeat(v);
    this.drawTimeline(v, edits);
  }

  private spanItem(s: Span): HTMLLIElement {
    const li = document.createElement('li');
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'span-btn';
    const [x0, y0, x1, y1] = s.region;
    btn.textContent = `${secs(s.first, this.fps)}–${secs(s.last + 1, this.fps)} s, across ${pct(x0)}–${pct(x1)} and down ${pct(y0)}–${pct(y1)}, up to ${s.peak.toFixed(0)} levels off`;
    btn.addEventListener('click', () => this.seekTo(s));
    li.append(btn);
    return li;
  }

  private seekTo(s: Span) {
    this.video.pause();
    this.video.currentTime = ((s.first + s.last + 1) / 2) / this.fps;
  }

  private drawHeat(v: Verdict) {
    this.heat.width = v.cols;
    this.heat.height = v.rows;
    const ctx = this.heat.getContext('2d');
    if (!ctx) return;
    const image = ctx.createImageData(v.cols, v.rows);
    for (let i = 0; i < v.heat.length; i++) {
      const h = v.heat[i];
      if (h <= 1) continue;
      const a = Math.min(1, 0.35 + (h - 1) / 6);
      image.data.set([255, 173, 90, Math.round(a * 200)], i * 4);
    }
    ctx.putImageData(image, 0, 0);
  }

  private drawTimeline(v: Verdict, edits: Span[]) {
    this.timeline.hidden = false;
    this.timeline.replaceChildren();
    for (const s of edits) {
      const mark = document.createElement('button');
      mark.type = 'button';
      mark.className = 'mark-span';
      mark.style.left = pct(s.first / v.frames);
      mark.style.width = `max(3px, ${pct((s.last - s.first + 1) / v.frames)})`;
      mark.setAttribute('aria-label', `Edited from ${secs(s.first, this.fps)} to ${secs(s.last + 1, this.fps)} seconds`);
      mark.addEventListener('click', () => this.seekTo(s));
      this.timeline.append(mark);
    }
    const head = document.createElement('span');
    head.className = 'playhead';
    this.timeline.append(head);
    this.drawPlayhead();
  }

  private drawPlayhead() {
    const head = this.timeline.querySelector<HTMLElement>('.playhead');
    if (head && this.video.duration) head.style.left = pct(this.video.currentTime / this.video.duration);
  }
}
