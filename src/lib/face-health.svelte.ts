// One answer, for every panel, to "why can't this font be shown?".
//
// A preview that fails (lib/fonts.ts) or outlines that can't be read
// (OutlinePanel) ask the backend once; the answer is kept here and every
// panel shows the same message from it. Cleared after a rescan, since that's
// what usually fixes it.

import { api, type FaceHealth } from './api';

export type IssueKind = 'gone' | 'missing' | 'unreadable' | 'unsupported' | 'damaged' | 'engine';

export interface FaceIssue {
  kind: IssueKind;
  title: string;
  hint: string;
  /** The file, and the nearest folder that still exists, when known. */
  path: string | null;
  folder: string | null;
  detail: string | null;
}

export const faceIssues = $state<Record<string, FaceIssue>>({});
const asking = new Set<string>();

/** Actions the message offers, wired up by App. */
export const issueActions = {
  rescan: (_folder: string | null): Promise<unknown> => Promise.resolve(),
};

const name = (p: string | null) => (p ? (p.split(/[\\/]/).filter(Boolean).pop() ?? p) : '');

export function describe(h: FaceHealth | null): FaceIssue {
  if (!h) {
    return {
      kind: 'gone', title: 'This font is no longer in your library',
      hint: 'It was removed since the list was loaded. Rescan to refresh the list.',
      path: null, folder: null, detail: null,
    };
  }
  const base = { path: h.path, folder: h.folder, detail: h.detail };
  switch (h.kind) {
    case 'missing':
      return { ...base, kind: 'missing', title: 'File moved or deleted',
        hint: `${name(h.path)} isn't where it was indexed. Rescan the folder to find it again or remove it.` };
    case 'unreadable':
      return { ...base, kind: 'unreadable', title: "Can't read this file",
        hint: 'Check that its drive is connected and that you can open the file, then try again.' };
    case 'unsupported':
      return { ...base, kind: 'unsupported', title: "This format can't be previewed",
        hint: 'Font Manager lists it, but can only preview and switch on TrueType and OpenType fonts.' };
    case 'damaged':
      return { ...base, kind: 'damaged', title: 'This file is damaged',
        hint: "It doesn't read as a complete font. Replace it with a fresh copy, then rescan." };
    default:
      return { ...base, kind: 'engine', title: "Can't draw a preview of this font",
        hint: "The file reads fine, but the preview engine can't draw it. Outlines and details still work." };
  }
}

/** Find out why a face failed, once. Google previews (prefixed ids) are skipped. */
export async function diagnose(id: string): Promise<void> {
  if (!id || id.includes(':') || faceIssues[id] || asking.has(id)) return;
  asking.add(id);
  try {
    faceIssues[id] = describe(await api.faceHealth(id));
  } catch {
    faceIssues[id] = describe({ kind: 'unreadable', path: '', folder: null, detail: null });
  } finally {
    asking.delete(id);
  }
}

/** After a rescan: forget every answer, so panels try again. */
export function clearIssues(): void {
  for (const k of Object.keys(faceIssues)) delete faceIssues[k];
}
