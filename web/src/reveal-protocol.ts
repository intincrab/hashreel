export type Revealed = {
  source: string;
  fragment: string;
  /** Frames decoded, and how many carried a readable packet. */
  frames: number;
  matched: number;
  packets: number;
  /** Signal-to-noise of the weakest packet. */
  margin: number;
};

export type Span = {
  first: number;
  last: number;
  /** x0, y0, x1, y1 in 0..1 of the frame. */
  region: Float32Array;
  peak: number;
  /** False for faint differences that look like compression. */
  edited: boolean;
};

export type Verdict = {
  authentic: boolean;
  frames: number;
  cols: number;
  rows: number;
  noise: number;
  spans: Span[];
  /** Per block (row-major), worst difference ÷ threshold within edits. */
  heat: Float32Array;
};

export type ToReveal = { type: 'start'; job: number; file: File };

export type FromReveal =
  | { type: 'progress'; job: number; phase: 'read' | 'proof'; progress: number }
  | { type: 'revealed'; job: number; revealed: Revealed; width: number; height: number; fps: number }
  | { type: 'verdict'; job: number; verdict: Verdict }
  | { type: 'failed'; job: number; phase: 'read' | 'proof'; message: string };
