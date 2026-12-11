import intro from '../../examples/intro.rhai?raw';
import orbits from '../../examples/orbits.rhai?raw';
import chart from '../../examples/chart.rhai?raw';
import terminal from '../../examples/terminal.rhai?raw';
import ripple from '../../examples/ripple.rhai?raw';

export type Example = { id: string; name: string; kind: string; tags: string[]; code: string };

export const EXAMPLES: Example[] = [
  { id: 'intro', name: 'This video is a link', kind: 'Words in time', tags: ['text', 'seg', 'easing'], code: intro },
  { id: 'orbits', name: 'Orbits', kind: 'Particles and light', tags: ['blend', 'noise', 'loop'], code: orbits },
  { id: 'chart', name: 'Bar chart', kind: 'Data that moves', tags: ['data', 'text', 'back ease'], code: chart },
  { id: 'terminal', name: 'Terminal', kind: 'A session, typed out', tags: ['mono', 'typing', 'cursor'], code: terminal },
  { id: 'ripple', name: 'Ripple', kind: 'Rings on water', tags: ['circles', 'loop', 'hsl'], code: ripple },
];
