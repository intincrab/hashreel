import type { FromWorker, ReelConfig, ToWorker } from './protocol';

export type { ReelConfig };
export type ReelError = { message: string; line: number | null; phase: 'load' | 'draw' | 'hang' };

type Request = { seq: number; sentAt: number; resolve?: (bitmap: ImageBitmap) => void; reject?: (err: Error) => void };

// The engine caps script steps per frame, so this only catches pathological
// drawing (or a wedged worker). Export frames get longer.
const HANG_MS = 5000;

/** Hosts the reel worker and its canvas; restarts both if the worker wedges. */
export class Stage {
  config: ReelConfig | null = null;
  onReady: (config: ReelConfig, restored: boolean) => void = () => {};
  onError: (error: ReelError) => void = () => {};

  private worker!: Worker;
  private canvas!: HTMLCanvasElement;
  private gen = 0;
  private liveGen = -1;
  private loadSentAt = 0;
  /** When the worker finished loading WASM; 0 until then. */
  private bootedAt = 0;
  private queuedLoad: { code: string; bytes: number } | null = null;
  private lastGood: { code: string; bytes: number } | null = null;
  private restoring = false;
  private seq = 0;
  private inflight: Request | null = null;
  private queuedDraw: number | null = null;
  private readonly host: HTMLElement;

  constructor(host: HTMLElement) {
    this.host = host;
    this.start();
    window.setInterval(() => this.watchdog(), 500);
  }

  load(code: string, bytes: number): void {
    this.queuedLoad = { code, bytes };
    this.loadSentAt = performance.now();
    this.post({ type: 'load', gen: ++this.gen, code, bytes });
  }

  /** Draws time t. Latest call wins; frames are dropped while one is drawing. */
  show(t: number): void {
    if (this.liveGen < 0) return;
    if (this.inflight) {
      this.queuedDraw = t;
      return;
    }
    this.inflight = { seq: ++this.seq, sentAt: performance.now() };
    this.post({ type: 'draw', t, seq: this.inflight.seq });
  }

  /** Renders frame `frame` with its source grain. Await one grab at a time. */
  grab(frame: number): Promise<ImageBitmap> {
    return new Promise((resolve, reject) => {
      const send = () => {
        if (this.liveGen < 0) return reject(new Error('The reel isn’t running.'));
        this.inflight = { seq: ++this.seq, sentAt: performance.now(), resolve, reject };
        this.post({ type: 'grab', frame, seq: this.inflight.seq });
      };
      this.queuedDraw = null;
      if (!this.inflight) return send();
      const waitForIdle = () => (this.inflight ? requestAnimationFrame(waitForIdle) : send());
      requestAnimationFrame(waitForIdle);
    });
  }

  private start(): void {
    this.canvas?.remove();
    this.worker?.terminate();
    this.liveGen = -1;
    this.bootedAt = 0;
    this.inflight = null;
    this.queuedDraw = null;
    const canvas = document.createElement('canvas');
    canvas.setAttribute('aria-label', 'Reel preview');
    this.host.append(canvas);
    this.canvas = canvas;
    this.worker = new Worker(new URL('./reel.worker.ts', import.meta.url), { type: 'module' });
    this.worker.onmessage = (event: MessageEvent<FromWorker>) => this.receive(event.data);
    this.worker.onerror = (event) => {
      event.preventDefault();
      this.onError({ message: `The renderer crashed: ${event.message || 'unknown error'}`, line: null, phase: 'hang' });
    };
    const offscreen = canvas.transferControlToOffscreen();
    this.post({ type: 'init', canvas: offscreen }, [offscreen]);
  }

  private post(message: ToWorker, transfer: Transferable[] = []): void {
    this.worker.postMessage(message, transfer);
  }

  private receive(msg: FromWorker): void {
    if (msg.type === 'booted') {
      this.bootedAt = performance.now();
      return;
    }
    if (msg.gen !== this.gen && msg.gen !== this.liveGen) return;
    switch (msg.type) {
      case 'ready':
        if (msg.gen !== this.gen) return;
        this.liveGen = msg.gen;
        this.lastGood = this.queuedLoad;
        this.queuedLoad = null;
        this.config = msg.config;
        this.onReady(msg.config, this.restoring);
        this.restoring = false;
        break;
      case 'error':
        if (msg.gen === this.gen && msg.phase === 'load') this.queuedLoad = null;
        this.onError({ message: msg.message, line: msg.line, phase: msg.phase });
        break;
      case 'drawn':
      case 'frame':
      case 'grab-failed': {
        if (!this.inflight || msg.seq !== this.inflight.seq) return;
        const request = this.inflight;
        this.inflight = null;
        if (msg.type === 'frame') request.resolve?.(msg.bitmap);
        else if (msg.type === 'grab-failed') request.reject?.(new Error('A frame failed to draw. Fix the error and try again.'));
        if (this.queuedDraw !== null) {
          const t = this.queuedDraw;
          this.queuedDraw = null;
          this.show(t);
        }
        break;
      }
    }
  }

  private watchdog(): void {
    const now = performance.now();
    const limit = this.inflight?.resolve ? HANG_MS * 2 : HANG_MS;
    // Downloading and compiling the WASM doesn't count against the reel.
    const loadHung = this.queuedLoad !== null && this.bootedAt > 0 && now - Math.max(this.loadSentAt, this.bootedAt) > HANG_MS;
    const drawHung = this.inflight !== null && now - this.inflight.sentAt > limit;
    if (!loadHung && !drawHung) return;
    this.inflight?.reject?.(new Error('The reel stopped responding.'));
    const restore = loadHung ? this.lastGood : null;
    this.start();
    this.queuedLoad = null;
    this.config = restore ? this.config : null;
    if (restore) {
      this.restoring = true;
      this.load(restore.code, restore.bytes);
    }
    const what = loadHung ? 'to start' : 'to draw a frame';
    this.onError({ message: `The reel took more than ${HANG_MS / 1000} s ${what}, so it was stopped.`, line: null, phase: 'hang' });
  }
}
