export type ReelConfig = { width: number; height: number; fps: number; duration: number };

export type ToWorker =
  | { type: 'init'; canvas: OffscreenCanvas }
  | { type: 'load'; gen: number; code: string; bytes: number }
  | { type: 'draw'; seq: number; t: number }
  | { type: 'grab'; seq: number; frame: number };

export type FromWorker =
  | { type: 'booted' }
  | { type: 'ready'; gen: number; config: ReelConfig }
  | { type: 'error'; gen: number; phase: 'load' | 'draw'; message: string; line: number | null }
  | { type: 'drawn'; gen: number; seq: number }
  | { type: 'frame'; gen: number; seq: number; bitmap: ImageBitmap }
  | { type: 'grab-failed'; gen: number; seq: number };
