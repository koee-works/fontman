// Variable-font axis positions, shared by the inspector and the outlines
// panel so moving a slider in one is seen in the other. Kept per face for the
// session; not saved, because the defaults are what a font opens at.

import type { FaceDetail } from './api';

/** Positions by face id, then by axis tag. Missing entries mean the default. */
export const axisPositions = $state<Record<string, Record<string, number>>>({});

/** Where an axis sits for a face: its set position, else its default. */
export function axisPosition(face: Pick<FaceDetail, 'faceId' | 'axes'>, tag: string): number {
  const set = axisPositions[face.faceId]?.[tag];
  if (set !== undefined) return set;
  return face.axes.find((a) => a.tag === tag)?.default ?? 0;
}

export function setAxisPosition(faceId: string, tag: string, value: number): void {
  (axisPositions[faceId] ??= {})[tag] = value;
}

/** Positions set for a face, as (tag, value) pairs for the backend. */
export function axisSettings(faceId: string | null): [string, number][] {
  if (!faceId) return [];
  return Object.entries(axisPositions[faceId] ?? {});
}

/** Each face's axes as the inspector last saw them: names and defaults. */
const known = $state<Record<string, { tag: string; name: string | null; default: number }[]>>({});

/** Called by the inspector, which has the full face record. */
export function registerAxes(face: Pick<FaceDetail, 'faceId' | 'axes'>): void {
  if (!known[face.faceId]) known[face.faceId] = face.axes.map((a) => ({ tag: a.tag, name: a.name, default: a.default }));
}

/** Axes set away from their defaults for a face, for labels. */
export function changedAxes(faceId: string | null | undefined): { tag: string; label: string; value: number }[] {
  if (!faceId) return [];
  const set = axisPositions[faceId];
  if (!set) return [];
  return (known[faceId] ?? [])
    .filter((a) => set[a.tag] !== undefined && set[a.tag] !== a.default)
    .map((a) => ({ tag: a.tag, label: a.name ?? a.tag, value: set[a.tag]! }));
}

/** "Weight 350, Width 90". */
export function describeAxes(list: { label: string; value: number }[]): string {
  return list.map((a) => `${a.label} ${Math.round(a.value * 10) / 10}`).join(', ');
}
