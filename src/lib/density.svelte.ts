// Density: how much room the interface gives itself. Three settings, chosen
// in Settings → Appearance:
//
//   condensed    tighter spacing and smaller controls, more on screen
//   regular      the default
//   comfortable  more space and larger click targets
//
// It changes the interface only: spacing, control and bar heights. Font
// previews and text sizes stay as they are. The tokens are written onto
// <html> (see app.css for the regular values), so every component that uses
// them follows.

export type Density = 'condensed' | 'regular' | 'comfortable';

export interface DensityTokens {
  /** --s-1 … --s-8, the spacing scale. */
  space: [number, number, number, number, number, number, number, number];
  controlSm: number;
  control: number;
  /** Toolbars along the top of a view: the sample bar, Settings, Compare. */
  bar: number;
  /** Panel headers, such as Outlines & metrics. */
  panelHead: number;
  /** Rows in the sidebar's lists. */
  navRow: number;
  status: number;
  /** The filter and sort row under the toolbar. */
  filterBar: number;
  /** Multiplier for row-height estimates in the font list. */
  scale: number;
}

export const DENSITIES: Record<Density, DensityTokens> = {
  // Every value is on the 4px grid; bars, panel headers and rows on the 8px
  // grid wherever the step allows.
  condensed: {
    space: [4, 4, 8, 12, 12, 16, 24, 32],
    controlSm: 20,
    control: 24,
    bar: 40,
    panelHead: 32,
    navRow: 24,
    status: 24,
    filterBar: 32,
    scale: 0.8,
  },
  regular: {
    space: [4, 8, 12, 16, 24, 24, 32, 48],
    controlSm: 24,
    control: 32,
    bar: 48,
    panelHead: 40,
    navRow: 32,
    status: 28,
    filterBar: 40,
    scale: 1,
  },
  comfortable: {
    space: [4, 8, 16, 24, 32, 32, 48, 64],
    controlSm: 28,
    control: 36,
    bar: 56,
    panelHead: 48,
    navRow: 40,
    status: 32,
    filterBar: 48,
    scale: 1.2,
  },
};

const KEY = 'density';

function stored(): Density {
  try {
    const v = localStorage.getItem(KEY);
    return v === 'condensed' || v === 'comfortable' ? v : 'regular';
  } catch {
    return 'regular';
  }
}

class DensityState {
  current = $state<Density>(stored());
  tokens = $derived(DENSITIES[this.current]);

  constructor() {
    this.apply();
  }

  set(d: Density) {
    this.current = d;
    try {
      localStorage.setItem(KEY, d);
    } catch {
      /* not remembered */
    }
    this.apply();
  }

  apply() {
    if (typeof document === 'undefined') return;
    const t = DENSITIES[this.current];
    const root = document.documentElement;
    root.dataset.density = this.current;
    t.space.forEach((v, i) => root.style.setProperty(`--s-${i + 1}`, `${v}px`));
    root.style.setProperty('--control-sm', `${t.controlSm}px`);
    root.style.setProperty('--control', `${t.control}px`);
    root.style.setProperty('--bar', `${t.bar}px`);
    root.style.setProperty('--panel-head', `${t.panelHead}px`);
    root.style.setProperty('--nav-row', `${t.navRow}px`);
    root.style.setProperty('--status', `${t.status}px`);
    root.style.setProperty('--filter-bar', `${t.filterBar}px`);
  }
}

export const density = new DensityState();
