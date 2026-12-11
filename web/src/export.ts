import {
  BufferTarget,
  Mp4OutputFormat,
  Output,
  QUALITY_HIGH,
  VideoSample,
  VideoSampleSource,
  getFirstEncodableVideoCodec,
} from 'mediabunny';
import type { ReelConfig } from './protocol';

export type ExportProgress = (done: number, total: number) => void;

/** Renders every frame through `grab` (which weaves in the source grain) and
 * encodes an MP4 in the browser. */
export async function exportMp4(
  config: ReelConfig,
  grab: (frame: number) => Promise<ImageBitmap>,
  onProgress: ExportProgress,
  signal: AbortSignal,
): Promise<Blob> {
  if (typeof VideoEncoder === 'undefined') {
    throw new Error('This browser can’t encode video. Try a recent Chrome, Edge, Firefox or Safari.');
  }
  const { width, height, fps, duration } = config;
  const codec = await getFirstEncodableVideoCodec(['avc', 'vp9', 'av1'], { width, height, quality: QUALITY_HIGH });
  if (!codec) throw new Error(`This browser can’t encode ${width}×${height} video.`);

  const output = new Output({ format: new Mp4OutputFormat({ fastStart: 'in-memory' }), target: new BufferTarget() });
  const source = new VideoSampleSource({ codec, quality: QUALITY_HIGH, keyFrameInterval: 2 });
  output.addVideoTrack(source, { frameRate: fps });
  await output.start();

  const total = Math.max(1, Math.round(duration * fps));
  try {
    for (let i = 0; i < total; i++) {
      if (signal.aborted) throw new DOMException('Export cancelled', 'AbortError');
      const bitmap = await grab(i);
      const sample = new VideoSample(bitmap, { timestamp: i / fps, duration: 1 / fps });
      try {
        await source.add(sample);
      } finally {
        sample.close();
        bitmap.close();
      }
      onProgress(i + 1, total);
    }
    await output.finalize();
  } catch (err) {
    await output.cancel().catch(() => {});
    throw err;
  }
  const buffer = output.target.buffer;
  if (!buffer) throw new Error('The encoder produced no data.');
  return new Blob([buffer], { type: 'video/mp4' });
}
