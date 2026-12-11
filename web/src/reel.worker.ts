/// <reference lib="webworker" />
// Owns the WASM reel and the visible canvas. While new code loads, the
// previous reel keeps drawing, so a typo never blanks the preview.
import init, { WasmReel } from './wasm/hashreel.js';
import type { ToWorker } from './protocol';

declare const self: DedicatedWorkerGlobalScope;

let ctx: OffscreenCanvasRenderingContext2D | null = null;
let reel: WasmReel | null = null;
let code = '';
let grained = false;
let gen = -1;
let reportedDrawError = false;
const ready = init().then(() => self.postMessage({ type: 'booted' }));

type ReelFailure = { message?: unknown; line?: unknown };

function failure(err: unknown): { message: string; line: number | null } {
  const e = (err ?? {}) as ReelFailure;
  const message = typeof e.message === 'string' ? e.message : String(err);
  return { message, line: typeof e.line === 'number' ? e.line : null };
}

/** Draws time `t` for the preview, or frame `frame` with source grain for export. */
function paint(at: { t: number } | { frame: number }): ImageData | null {
  if (!reel || !ctx) return null;
  let pixels: Uint8Array;
  try {
    if ('frame' in at) {
      if (!grained) {
        grained = true;
        reel.embed_source(code); // false only past ~2 KB of packed source: export plain
      }
      pixels = reel.render_frame(at.frame);
    } else {
      pixels = reel.render(at.t);
    }
  } catch (err) {
    if (!reportedDrawError) {
      reportedDrawError = true;
      self.postMessage({ type: 'error', gen, phase: 'draw', ...failure(err) });
    }
    return null;
  }
  const image = new ImageData(new Uint8ClampedArray(pixels.buffer as ArrayBuffer, pixels.byteOffset, pixels.byteLength), reel.width, reel.height);
  ctx.putImageData(image, 0, 0);
  return image;
}

self.onmessage = async (event: MessageEvent<ToWorker>) => {
  const msg = event.data;
  await ready;
  switch (msg.type) {
    case 'init':
      ctx = msg.canvas.getContext('2d', { alpha: false });
      break;
    case 'load': {
      let next: WasmReel;
      try {
        next = new WasmReel(msg.code, msg.bytes);
      } catch (err) {
        self.postMessage({ type: 'error', gen: msg.gen, phase: 'load', ...failure(err) });
        return;
      }
      reel?.free();
      reel = next;
      code = msg.code;
      grained = false;
      gen = msg.gen;
      reportedDrawError = false;
      if (ctx) {
        ctx.canvas.width = reel.width;
        ctx.canvas.height = reel.height;
      }
      const config = { width: reel.width, height: reel.height, fps: reel.fps, duration: reel.duration };
      self.postMessage({ type: 'ready', gen, config });
      break;
    }
    case 'draw':
      paint({ t: msg.t });
      self.postMessage({ type: 'drawn', gen, seq: msg.seq });
      break;
    case 'grab': {
      const image = paint({ frame: msg.frame });
      if (!image) {
        self.postMessage({ type: 'grab-failed', gen, seq: msg.seq });
        return;
      }
      const bitmap = await createImageBitmap(image);
      self.postMessage({ type: 'frame', gen, seq: msg.seq, bitmap }, [bitmap]);
      break;
    }
  }
};
