/// <reference lib="webworker" />
// Reveal: decode a video, read the source back out of its grain, then
// re-render every frame from that source and compare it with the copy.
import { ALL_FORMATS, BlobSource, CanvasSink, Input } from 'mediabunny';
import init, { WasmGrainReader, WasmVerifier } from './wasm/hashreel.js';
import type { FromReveal, Revealed, ToReveal, Verdict } from './reveal-protocol';

declare const self: DedicatedWorkerGlobalScope;

const ready = init();
const post = (msg: FromReveal) => self.postMessage(msg);
type Failure = { message?: unknown };
const messageOf = (err: unknown) => {
  const m = (err as Failure | null)?.message;
  return typeof m === 'string' ? m : String(err);
};

/** Calls `each` with every frame's RGBA and its time from the first frame. */
async function eachFrame(file: File, each: (rgba: Uint8Array, time: number, progress: number) => void) {
  const input = new Input({ source: new BlobSource(file), formats: ALL_FORMATS });
  try {
    const track = await input.getPrimaryVideoTrack();
    if (!track) throw new Error('This file has no video in it.');
    if (!(await track.canDecode())) throw new Error('This browser can’t decode this video’s format.');
    const duration = (await track.computeDuration()) || 1;
    const sink = new CanvasSink(track, { poolSize: 2 });
    let t0: number | null = null;
    for await (const { canvas, timestamp } of sink.canvases()) {
      t0 ??= timestamp;
      const ctx = (canvas as OffscreenCanvas).getContext('2d') as OffscreenCanvasRenderingContext2D;
      const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
      each(new Uint8Array(data.buffer, data.byteOffset, data.byteLength), timestamp - t0, Math.min(1, timestamp / duration));
    }
  } finally {
    input.dispose();
  }
}

async function size(file: File): Promise<{ width: number; height: number }> {
  const input = new Input({ source: new BlobSource(file), formats: ALL_FORMATS });
  try {
    const track = await input.getPrimaryVideoTrack();
    if (!track) throw new Error('This file has no video in it.');
    return { width: track.displayWidth, height: track.displayHeight };
  } finally {
    input.dispose();
  }
}

async function reveal(file: File, job: number) {
  await ready;
  let phase: 'read' | 'proof' = 'read';
  try {
    const { width, height } = await size(file);
    const reader = new WasmGrainReader(width, height);
    let last = 0;
    let count = 0;
    let end = 0;
    await eachFrame(file, (rgba, time, progress) => {
      reader.push_rgba(rgba, time);
      count++;
      end = time;
      if (performance.now() - last > 100) {
        last = performance.now();
        post({ type: 'progress', job, phase, progress });
      }
    });
    let revealed: Revealed;
    try {
      revealed = reader.read() as Revealed;
    } finally {
      reader.free();
    }
    const fps = count > 1 && end > 0 ? (count - 1) / end : 30;
    post({ type: 'revealed', job, revealed, width, height, fps });

    phase = 'proof';
    const verifier = new WasmVerifier(revealed.source, revealed.fragment.length, width, height);
    try {
      await eachFrame(file, (rgba, time, progress) => {
        verifier.push_rgba(rgba, time);
        if (performance.now() - last > 100) {
          last = performance.now();
          post({ type: 'progress', job, phase, progress });
        }
      });
      post({ type: 'verdict', job, verdict: verifier.verdict() as Verdict });
    } finally {
      verifier.free();
    }
  } catch (err) {
    post({ type: 'failed', job, phase, message: messageOf(err) });
  }
}

self.onmessage = (event: MessageEvent<ToReveal>) => {
  const msg = event.data;
  if (msg.type === 'start') void reveal(msg.file, msg.job);
};
