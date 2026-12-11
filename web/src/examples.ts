import intro from '../../examples/intro.rhai?raw';
import orbits from '../../examples/orbits.rhai?raw';
import chart from '../../examples/chart.rhai?raw';
import terminal from '../../examples/terminal.rhai?raw';
import ripple from '../../examples/ripple.rhai?raw';

export type Example = { id: string; name: string; code: string };

export const EXAMPLES: Example[] = [
  { id: 'intro', name: 'This video is a link', code: intro },
  { id: 'orbits', name: 'Orbits', code: orbits },
  { id: 'chart', name: 'Bar chart', code: chart },
  { id: 'terminal', name: 'Terminal', code: terminal },
  { id: 'ripple', name: 'Ripple', code: ripple },
];
