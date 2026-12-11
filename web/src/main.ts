import '@fontsource-variable/mona-sans/wdth.css';
import '@fontsource-variable/jetbrains-mono/wght.css';
import './style.css';
import init, { decode, encode } from './wasm/hashreel.js';
import { createEditor } from './editor';
import { EXAMPLES } from './examples';
import { Reveal } from './reveal';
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
    }
    scrub.value = String(t);
    scrub.style.setProperty('--progress', `${(t / config.duration) * 100}%`);
    timeEl.textContent = `${t.toFixed(2)} / ${config.duration.toFixed(2)}`;
  }
  requestAnimationFrame(tick);
}
requestAnimationFrame(tick);

function fit() {
  if (!config) return;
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

/** How far a link of this length travels: three dots fit anywhere, one fits almost nowhere. */
function describeSize(chars: number): { level: number; note: string } {
  if (chars <= 2000) return { level: 3, note: 'Short enough to paste anywhere' };
  if (chars <= 8000) return { level: 2, note: 'Some chat apps may cut it' };
  return { level: 1, note: 'Too long for most chat apps' };
}

function apply(code: string) {
  fragment = encode(code);
  history.replaceState(null, '', `#${fragment}`);
  const { level, note } = describeSize(fragment.length);
  sizeEl.textContent = `${fragment.length.toLocaleString('en')} characters`;
  sizeDots.dataset.level = String(level);
  sizeText.textContent = note;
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

// The example shelf: a poster, what it is, and how much of a pasteable link it uses.
const LINK_BUDGET = 2000;
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, text?: string) {
  const node = document.createElement(tag);
  node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

for (const ex of EXAMPLES) {
  const chars = encode(ex.code).length;
  const item = el('li', 'item');
  item.dataset.id = ex.id;

  const poster = el('div', 'item__poster');
  const img = new Image();
  img.src = `${import.meta.env.BASE_URL}examples/${ex.id}.jpg`;
  img.alt = '';
  img.decoding = 'async';
  img.loading = 'lazy';
  poster.append(img, el('span', 'item__badge', 'On the stage'));

  const used = Math.min(5, Math.max(1, Math.ceil((chars / LINK_BUDGET) * 5)));
  const dots = el('span', 'dots dots--five');
  dots.setAttribute('aria-hidden', 'true');
  for (let i = 0; i < 5; i++) dots.append(el('i', i < used ? 'on' : ''));
  const budget = el('p', 'item__budget');
  budget.append(dots, document.createTextNode(`${chars.toLocaleString('en')} of ${LINK_BUDGET.toLocaleString('en')} characters`));

  const tags = el('ul', 'item__tags');
  for (const tag of ex.tags) tags.append(el('li', 'chip', tag));

  const open = el('button', 'pill pill--lamp pill--small', 'Open');
  open.type = 'button';
  open.setAttribute('aria-label', `Open ${ex.name}`);
  open.addEventListener('click', () => {
    editor.set(ex.code);
    seek(0);
    setPlaying(true);
    toStage();
  });

  item.append(poster, el('h3', 'item__name', ex.name), el('p', 'item__kind', ex.kind), budget, tags, open);
  examples.append(item);
}

/** The stage is the top of the page. */
function toStage() {
  window.scrollTo({ top: 0, behavior: reduceMotion.matches ? 'auto' : 'smooth' });
}

function markExample(code: string) {
  for (const item of examples.querySelectorAll<HTMLLIElement>('.item')) {
    const ex = EXAMPLES.find((e) => e.id === item.dataset.id);
    item.classList.toggle('is-current', ex?.code === code);
  }
}

let pending = 0;
const editor = createEditor($('editor'), initial, (code) => {
  window.clearTimeout(pending);
  pending = window.setTimeout(() => apply(code), 200);
});
markError = editor.markError;

function setCodeVisible(visible: boolean) {
  main.classList.toggle('no-code', !visible);
  toggleCode.setAttribute('aria-pressed', String(visible));
  requestAnimationFrame(fit);
}
toggleCode.addEventListener('click', () => setCodeVisible(main.classList.contains('no-code')));

// Someone opening a link came to watch; a bare visit came to make one.
setCodeVisible(!opened || startError !== null);
apply(initial);
if (startError) showError({ message: startError, line: null, phase: 'load' });

window.addEventListener('hashchange', () => {
  if (location.hash.slice(1) === fragment) return;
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
