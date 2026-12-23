// Compare: two styles side by side, or one over the other. Remembered
// between launches (guarded: storage can be unavailable).

import type { FamilySummary } from './api';
import { faceNear } from './viewer/state.svelte';

export interface Pick {
  family: string;
  faceId: string;
}
export type Side = 'left' | 'right';
export type CompareMode = 'side' | 'overlay';

interface Saved {
  left: Pick | null;
  right: Pick | null;
  sample: string;
  size: number;
  mode: CompareMode;
}

const KEY = 'compare';
const DEFAULTS: Saved = { left: null, right: null, sample: '', size: 72, mode: 'side' };

function load(): Saved {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') };
  } catch {
    return { ...DEFAULTS };
  }
}

class CompareState {
  s = $state<Saved>(load());
  /** Set when Compare opens from one font: ask for the second. */
  askSecond = $state(false);
  /** Families from the saved comparison that are no longer in the library, to say so once. */
  replaced = $state<string[]>([]);

  save() {
    try {
      localStorage.setItem(KEY, JSON.stringify(this.s));
    } catch {
      /* not persisted */
    }
  }

  /**
   * Pick a style for a side. The two sides are never the same style: picking
   * the other side's style moves that side to what this one showed.
   */
  set(side: Side, pick: Pick) {
    const other: Side = side === 'left' ? 'right' : 'left';
    const before = this.s[side];
    this.s[side] = pick;
    // Nothing to move there: `resolve` finds another style.
    if (this.s[other]?.faceId === pick.faceId) this.s[other] = before?.faceId === pick.faceId ? null : before;
    this.save();
  }

  /**
   * Pick a family for a side, at the style nearest the other side's weight,
   * or the next nearest when the other side already shows that one.
   */
  setFamily(side: Side, fam: FamilySummary, nearWeight = 400) {
    const taken = this.s[side === 'left' ? 'right' : 'left']?.faceId;
    const free = fam.faces.filter((x) => x.id !== taken);
    const face = faceNear(free, nearWeight) ?? fam.faces[0];
    if (face) this.set(side, { family: fam.name, faceId: face.id });
  }

  swap() {
    [this.s.left, this.s.right] = [this.s.right, this.s.left];
    this.save();
  }

  /**
   * Make both sides point at styles that exist. A missing left takes
   * `preferred` (the style open in the inspector) or the first family; a
   * missing right takes another style of the left's family, or the next family.
   */
  resolve(families: FamilySummary[], preferred?: Pick) {
    const exists = (p: Pick | null) => !!p && families.some((f) => f.faces.some((x) => x.id === p.faceId));
    const gone: string[] = [];
    if (this.s.left && !exists(this.s.left)) gone.push(this.s.left.family);
    if (this.s.right && !exists(this.s.right)) gone.push(this.s.right.family);
    if (gone.length) this.replaced = [...new Set(gone)];
    if (!exists(this.s.left)) {
      const fam = families[0];
      this.s.left = preferred ?? (fam && fam.faces[0] ? { family: fam.name, faceId: fam.faces[0].id } : null);
    }
    const same = this.s.right?.faceId === this.s.left?.faceId;
    if ((same || !exists(this.s.right)) && this.s.left) {
      const leftFam = families.find((f) => f.name === this.s.left!.family);
      const other = leftFam?.faces.find((x) => x.id !== this.s.left!.faceId);
      const next = families.find((f) => f.name !== this.s.left!.family);
      this.s.right = other
        ? { family: leftFam!.name, faceId: other.id }
        : next && next.faces[0]
          ? { family: next.name, faceId: next.faces[0].id }
          : null;
    }
    this.save();
  }
}

export const compare = new CompareState();
