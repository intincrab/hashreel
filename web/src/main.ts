import '@fontsource-variable/inter/opsz.css';
import '@fontsource-variable/jetbrains-mono/wght.css';
import './style.css';
import init, { decode, encode } from './wasm/hashreel.js';
import { createEditor } from './editor';
import { EXAMPLES } from './examples';
import { Reveal } from './reveal';
import { Sheet } from './sheet';
import { Stage, type ReelConfig, type ReelError } from './stage';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const main = $<HTMLElement>('main');
const viewport = $<HTMLDivElement>('viewport');
const stageEl = $<HTMLDivElement>('stage');
const loading = $<HTMLDivElement>('loading');
const errorEl = $<HTMLDivElement>('error');
const playBtn = $<HTMLButtonElement>('play');
const scrub = $<HTMLInputElement>('scrub');
const timeEl = $<HTMLOutputElement>('time');
const sizeEl = $<HTMLSpanElement>('size');
const sizeDots = $<HTMLSpanElement>('size-dots');
const clock = $<HTMLElement>('clock');
const sizeText = $<HTMLSpanElement>('size-text');
const factScript = $<HTMLElement>('fact-script');
const factFrame = $<HTMLElement>('fact-frame');
const factLength = $<HTMLElement>('fact-length');
const toggleCode = $<HTMLButtonElement>('toggle-code');
const copyBtn = $<HTMLButtonElement>('copy');
const examples = $<HTMLUListElement>('examples');
const exportBtn = $<HTMLButtonElement>('export');
const exportStatus = $<HTMLSpanElement>('export-status');

type Failure = { message?: unknown };
const messageOf = (err: unknown) => {
  const m = (err as Failure | null)?.message;
  return typeof m === 'string' ? m : String(err);
};

// ── playback ───────────────────────────────────────────────────────────────

const stage = new Stage(stageEl);
const sheet = new Sheet($<HTMLOListElement>('sheet'), (seconds) => {
  seek(seconds);
  shown = -1;
});
let config: ReelConfig | null = null;
let playing = true;
let t = 0;
let anchor = performance.now();
let shown = -1;
let exporting: AbortController | null = null;

function setPlaying(next: boolean) {
  playing = next;
  anchor = performance.now() - t * 1000;
  playBtn.classList.toggle('paused', !playing);
  playBtn.setAttribute('aria-label', playing ? 'Pause' : 'Play');
}

function seek(seconds: number) {
  if (!config) return;
  t = Math.min(Math.max(seconds, 0), config.duration - 1 / config.fps);
  anchor = performance.now() - t * 1000;
}

function tick(now: number) {
  if (config && !exporting) {
    if (playing) t = ((now - anchor) / 1000) % config.duration;
    const frame = Math.floor(t * config.fps + 1e-6);
    if (frame !== shown) {
      shown = frame;
      stage.show(frame / config.fps);
      // Every half second is enough to follow a background that changes.
      if (frame % Math.max(1, Math.round(config.fps / 2)) === 0 || !viewport.style.backgroundColor) cornerOwed = 3;
      clock.textContent = `Drawing frame ${frame + 1} of ${Math.round(config.duration * config.fps)} in this tab.`;
    }
    sheet.offer(frame, stageEl.querySelector('canvas'));
    if (cornerOwed > 0 && --cornerOwed === 0) readCorner();
    scrub.value = String(t);
    scrub.style.setProperty('--progress', `${(t / config.duration) * 100}%`);
    timeEl.textContent = `${t.toFixed(2)} / ${config.duration.toFixed(2)}`;
  }
  requestAnimationFrame(tick);
}
requestAnimationFrame(tick);

const stacked = window.matchMedia('(max-width: 960px)');

/**
 * Side by side, the reel's column is as wide as the picture at the bench's
 * height, so there are no bars beside it, but never more than 55% of the row,
 * so the script keeps room. Both boxes always share one height; a reel too
 * wide for its box sits centred in it on its own background colour.
 */
function sizeBench(reel: ReelConfig) {
  const side = !stacked.matches && !main.classList.contains('no-code') && !main.classList.contains('revealing');
  if (!side) return;
  const css = getComputedStyle(main);
  const row = main.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
  // The stylesheet's height for the bench: clamp(340px, 100svh - 300px, 520px).
  const bench = Math.min(520, Math.max(340, window.innerHeight - 300));
  const controls = (viewport.nextElementSibling as HTMLElement).offsetHeight;
  const aspect = reel.width / reel.height;
  const hug = Math.round((bench - controls) * aspect);
  main.style.setProperty('--reel-w', `${Math.min(hug, Math.round(row * 0.55))}px`);
}
window.addEventListener('resize', () => requestAnimationFrame(fit));

// The box around the picture takes the reel's own background, read from the
// picture's corner a moment after a frame lands, so any space around it
// reads as more of the reel rather than as bars.
const corner = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
corner.canvas.width = corner.canvas.height = 1;
let cornerOwed = 0;
function readCorner() {
  const source = stageEl.querySelector('canvas');
  if (!source || !source.width) return;
  corner.drawImage(source, 0, 0, 1, 1, 0, 0, 1, 1);
  const [r, g, b] = corner.getImageData(0, 0, 1, 1).data;
  viewport.style.backgroundColor = `rgb(${r} ${g} ${b})`;
}

function fit() {
  if (!config) return;
  sizeBench(config);
  const css = getComputedStyle(viewport);
  const width = viewport.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
  const height = viewport.clientHeight - parseFloat(css.paddingTop) - parseFloat(css.paddingBottom);
  const scale = Math.max(0, Math.min(width / config.width, height / config.height));
  stageEl.style.width = `${Math.floor(config.width * scale)}px`;
  stageEl.style.height = `${Math.floor(config.height * scale)}px`;
}
new ResizeObserver(fit).observe(viewport);

// ── errors ─────────────────────────────────────────────────────────────────

let markError: (line: number | null) => void = () => {};

function showError(error: ReelError | null) {
  errorEl.hidden = !error;
  errorEl.textContent = error ? (error.line ? `Line ${error.line}: ${error.message}` : error.message) : '';
  markError(error?.line ?? null);
  // The script is where a mistake gets fixed, so keep it in view.
  if (error && main.classList.contains('no-code')) setCodeVisible(true);
}

stage.onReady = (next, restored) => {
  const first = !config;
  const changed = !config || config.width !== next.width || config.height !== next.height;
  config = next;
  loading.hidden = true;
  factFrame.textContent = `${next.width} × ${next.height}, ${next.fps} fps`;
  factLength.textContent = `${Number(next.duration.toFixed(2))} seconds, ${Math.round(next.duration * next.fps)} frames`;
  scrub.max = String(next.duration);
  scrub.step = String(1 / next.fps);
  if (t >= next.duration) seek(0);
  shown = -1;
  sheet.setReel(next);
  if (changed) fit();
  if (!restored) showError(null);
  if (first) setPlaying(playing);
};
stage.onError = (error) => {
  showError(error);
  // Nothing has ever drawn: show the code so the mistake can be fixed.
  if (!config) {
    loading.hidden = true;
    setCodeVisible(true);
  }
};

// ── the link ───────────────────────────────────────────────────────────────

let fragment = '';

/** How far a link of this length travels: three dots go anywhere, one almost nowhere. */
function describeSize(chars: number): { level: number; note: string } {
  if (chars <= 2000) return { level: 3, note: 'fits anywhere' };
  if (chars <= 8000) return { level: 2, note: 'some chat apps cut it' };
  return { level: 1, note: 'too long for most chat apps' };
}

function apply(code: string) {
  fragment = encode(code);
  history.replaceState(null, '', `#${fragment}`);
  const chars = fragment.length.toLocaleString('en');
  const { level, note } = describeSize(fragment.length);
  sizeEl.textContent = `${chars} characters in the link`;
  sizeText.textContent = note;
  sizeDots.dataset.level = String(level);
  factScript.textContent = `${code.length.toLocaleString('en')} characters`;
  markExample(code);
  stage.load(code, fragment.length);
}

// ── boot ───────────────────────────────────────────────────────────────────

await init();

let initial = EXAMPLES[0].code;
let startError: string | null = null;
const opened = location.hash.length > 1;
if (opened) {
  try {
    initial = decode(location.hash);
  } catch (err) {
    startError = messageOf(err);
  }
}

// The examples, one row each: poster, name, what it is, and its link length.
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, text?: string) {
  const node = document.createElement(tag);
  node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

for (const ex of EXAMPLES) {
  const li = el('li', '');
  const button = el('button', 'example');
  button.type = 'button';
  button.dataset.id = ex.id;
  button.title = `${ex.kind}, ${encode(ex.code).length.toLocaleString('en')} characters`;
  const img = new Image();
  img.src = `${import.meta.env.BASE_URL}examples/${ex.id}.jpg`;
  img.alt = '';
  img.decoding = 'async';
  button.append(img, el('span', 'example__name', ex.name));
  button.addEventListener('click', () => {
    editor.set(ex.code);
    seek(0);
    setPlaying(true);
    toStage();
  });
  li.append(button);
  examples.append(li);
}

/** The stage is the top of the page. */
function toStage() {
  if (window.scrollY > 0) window.scrollTo({ top: 0, behavior: reduceMotion.matches ? 'auto' : 'smooth' });
}

function markExample(code: string) {
  for (const row of examples.querySelectorAll<HTMLButtonElement>('.example')) {
    const ex = EXAMPLES.find((e) => e.id === row.dataset.id);
    if (ex?.code === code) row.setAttribute('aria-current', 'true');
    else row.removeAttribute('aria-current');
  }
}

let pending = 0;
const editor = createEditor($('editor'), initial, (code) => {
  window.clearTimeout(pending);
  pending = window.setTimeout(() => apply(code), 200);
});
markError = editor.markError;

// The script panel's two tabs.
const tabs = [
  { tab: $<HTMLButtonElement>('tab-script'), pane: $<HTMLElement>('editor-pane') },
  { tab: $<HTMLButtonElement>('tab-ref'), pane: $<HTMLElement>('ref-pane') },
];
for (const { tab } of tabs) {
  tab.addEventListener('click', () => {
    for (const other of tabs) {
      const on = other.tab === tab;
      other.tab.setAttribute('aria-selected', String(on));
      other.pane.hidden = !on;
    }
  });
}

function setCodeVisible(visible: boolean) {
  main.classList.toggle('no-code', !visible);
  toggleCode.setAttribute('aria-pressed', String(visible));
  toggleCode.textContent = visible ? 'Hide script' : 'Show script';
  requestAnimationFrame(fit);
}
toggleCode.addEventListener('click', () => setCodeVisible(main.classList.contains('no-code')));

// Someone opening a link came to watch; a bare visit came to make one.
setCodeVisible(!opened || startError !== null);
apply(initial);
if (startError) showError({ message: startError, line: null, phase: 'load' });

window.addEventListener('hashchange', () => {
  const hash = location.hash.slice(1);
  // An in-page anchor is not a reel.
  if (hash === fragment || (hash && document.getElementById(hash))) return;
  try {
    editor.set(decode(location.hash));
    seek(0);
  } catch (err) {
    showError({ message: messageOf(err), line: null, phase: 'load' });
  }
});

copyBtn.addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(location.href);
    copyBtn.textContent = 'Copied';
  } catch {
    copyBtn.textContent = 'Copy failed';
  }
  window.setTimeout(() => (copyBtn.textContent = 'Copy link'), 1600);
});

playBtn.addEventListener('click', () => setPlaying(!playing));
scrub.addEventListener('input', () => seek(Number(scrub.value)));

document.addEventListener('keydown', (event) => {
  const target = event.target as HTMLElement;
  if (target.closest('.cm-editor, input, select, textarea, video') || event.metaKey || event.ctrlKey || event.altKey) return;
  if (!config || reveal.active) return;
  if (event.key === ' ' || event.key === 'k') {
    event.preventDefault();
    setPlaying(!playing);
  } else if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
    event.preventDefault();
    setPlaying(false);
    seek(t + (event.key === 'ArrowRight' ? 1 : -1) / config.fps);
  } else if (event.key === 'Home') {
    seek(0);
  }
});

// ── reveal ─────────────────────────────────────────────────────────────────

const watch = $<HTMLElement>('watch');
const revealFile = $<HTMLInputElement>('reveal-file');
const drop = $<HTMLDivElement>('drop');
let resumeAfterReveal = false;

const reveal = new Reveal({
  onActive(active) {
    watch.classList.toggle('revealing', active);
    main.classList.toggle('revealing', active);
    if (active) {
      toStage();
      resumeAfterReveal = playing;
      setPlaying(false);
    } else {
      setPlaying(resumeAfterReveal);
      requestAnimationFrame(fit);
    }
  },
  onOpen(source) {
    editor.set(source);
    seek(0);
    setCodeVisible(true);
  },
});

$('reveal-pick').addEventListener('click', () => revealFile.click());
revealFile.addEventListener('change', () => {
  const file = revealFile.files?.[0];
  revealFile.value = '';
  if (file) reveal.start(file);
});

// Drop a video anywhere on the page.
const isFileDrag = (event: DragEvent) => Array.from(event.dataTransfer?.types ?? []).includes('Files');
let dragDepth = 0;
document.addEventListener('dragenter', (event) => {
  if (!isFileDrag(event)) return;
  dragDepth++;
  drop.hidden = false;
});
document.addEventListener('dragleave', () => {
  dragDepth = Math.max(0, dragDepth - 1);
  if (!dragDepth) drop.hidden = true;
});
document.addEventListener('dragover', (event) => {
  if (isFileDrag(event)) event.preventDefault();
});
document.addEventListener('drop', (event) => {
  if (!isFileDrag(event)) return;
  event.preventDefault();
  dragDepth = 0;
  drop.hidden = true;
  const file = Array.from(event.dataTransfer?.files ?? []).find((f) => f.type.startsWith('video/') || /\.(mp4|webm|mov|mkv|m4v)$/i.test(f.name));
  if (file) reveal.start(file);
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && reveal.active) reveal.close();
});

// ── export ─────────────────────────────────────────────────────────────────

exportBtn.addEventListener('click', async () => {
  if (exporting) {
    exporting.abort();
    return;
  }
  if (!config) return;
  const job = new AbortController();
  exporting = job;
  exportBtn.textContent = 'Cancel';
  const started = performance.now();
  try {
    // The encoder is only needed here, so it loads on first use.
    const { exportMp4 } = await import('./export');
    const blob = await exportMp4(
      config,
      (frame) => stage.grab(frame),
      (done, total) => {
        exportStatus.textContent = `Rendering ${Math.round((done / total) * 100)}%`;
      },
      job.signal,
    );
    const secs = ((performance.now() - started) / 1000).toFixed(1);
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `hashreel-${config.width}x${config.height}.mp4`;
    a.click();
    window.setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
    exportStatus.textContent = `${(blob.size / 1e6).toFixed(1)} MB in ${secs} s`;
  } catch (err) {
    exportStatus.textContent = job.signal.aborted ? 'Cancelled' : messageOf(err);
  } finally {
    exporting = null;
    shown = -1;
    exportBtn.textContent = 'Download MP4';
  }
});
