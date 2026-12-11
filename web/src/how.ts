// The How it works page: fills the diagrams' live slots with the first
// example's real link and sizes.
import '@fontsource-variable/inter/opsz.css';
import '@fontsource-variable/jetbrains-mono/wght.css';
import './style.css';
import init, { encode } from './wasm/hashreel.js';
import { EXAMPLES } from './examples';

await init();

const script = EXAMPLES[0].code;
const fragment = encode(script);
// After the version character, every 4 base64 characters are 3 bytes.
const packed = Math.floor(((fragment.length - 1) * 3) / 4);

const values: Record<string, (width: number) => string> = {
  head: (width) => fragment.slice(1, 1 + width),
  chars: () => fragment.length.toLocaleString('en'),
  script: () => new TextEncoder().encode(script).length.toLocaleString('en'),
  packed: () => packed.toLocaleString('en'),
};

for (const slot of document.querySelectorAll<HTMLElement>('[data-live]')) {
  const width = Number(slot.dataset.width);
  const value = values[slot.dataset.live ?? '']?.(width) ?? '';
  // Numbers line up on the right of their slot; text fills from the left.
  slot.textContent = /^[\d,]+$/.test(value) ? value.padStart(width) : value.padEnd(width).slice(0, width);
}
