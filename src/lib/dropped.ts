// What to call files dropped on the window, and what to say became of them.

import type { AddReport } from './api';

const baseName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;
const count = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString()} ${n === 1 ? one : many}`;

/** A shared collection or exported library data, not fonts. */
export const isDataFile = (path: string) => /\.json$/i.test(path);

/** "Lora.zip", or "3 items". */
export const describePaths = (paths: string[]) =>
  paths.length === 1 ? baseName(paths[0]!) : `${paths.length.toLocaleString()} items`;

/** The passing message. `added` is null when nothing new came in. */
export function addedText(what: string, r: AddReport, added: { styles: number; families: number } | null): string | null {
  const left = r.staticSkipped
    ? ` Left out ${count(r.staticSkipped, 'single-style file')} that the variable font already covers.`
    : '';
  if (added) {
    return `Added ${count(added.styles, 'style')} in ${count(added.families, 'family', 'families')} from ${what}.${left}`;
  }
  if (r.folders.length) {
    return `Added ${what}. It has no fonts that weren't already in your library.`;
  }
  // Only problems to report: the other message has them.
  if (!r.known && !r.inPlace && (r.failures.length || r.webFonts)) return null;
  return `Every font in ${what} was already in your library.${left}`;
}

/** What couldn't be used, or null. */
export function problemText(r: AddReport): string | null {
  const parts: string[] = [];
  const first = r.failures[0];
  if (first) {
    parts.push(
      r.failures.length === 1
        ? `Couldn't add ${first.name}. ${first.error}`
        : `Couldn't add ${count(r.failures.length, 'file')}, for example ${first.name}. ${first.error}`,
    );
  }
  if (r.webFonts) {
    parts.push(
      `Left out ${count(r.webFonts, 'web font')} (.woff or .woff2). Font Manager uses .ttf, .otf, .ttc and .otc files.`,
    );
  }
  return parts.length ? parts.join(' ') : null;
}
