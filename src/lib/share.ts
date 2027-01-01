// Sharing a collection: a picture with each font set in itself, and the same
// fonts as a plain list. Only names leave the app, never font files.
//
// The picture is drawn on a canvas, in real pixels, so what the dialog shows is
// exactly what's copied or saved.

import type { FaceSummary, FamilySummary } from './api';

export type ShareShape = 'square' | 'portrait' | 'story';

export const SHAPES: Record<ShareShape, { label: string; width: number; height: number; /** Clear space above and below. */ inset: number }> = {
  square: { label: 'Square', width: 1080, height: 1080, inset: 84 },
  portrait: { label: 'Portrait', width: 1080, height: 1350, inset: 84 },
  // Phones cover the top and bottom of a story with their own controls.
  story: { label: 'Story', width: 1080, height: 1920, inset: 250 },
};

/** Backgrounds, each with the ink that reads on it. */
export const COLOURS = [
  { id: 'white', label: 'White', paper: '#ffffff', ink: '#15181c' },
  { id: 'black', label: 'Black', paper: '#15181c', ink: '#ffffff' },
  { id: 'blue', label: 'Blue', paper: '#1f3fd6', ink: '#ffffff' },
  { id: 'green', label: 'Green', paper: '#0d5a41', ink: '#ffffff' },
  { id: 'red', label: 'Red', paper: '#f2583e', ink: '#15181c' },
  { id: 'yellow', label: 'Yellow', paper: '#ffcf33', ink: '#15181c' },
] as const;

export type ShareColour = (typeof COLOURS)[number]['id'];

export interface SharedFamily {
  name: string;
  /** The styles the collection holds. */
  faces: FaceSummary[];
  /** The one the picture is set in. */
  face: FaceSummary;
  styles: string;
}

/** A collection's fonts as the library lists them: families by name. */
export function sharedFamilies(families: FamilySummary[], faceIds: string[]): SharedFamily[] {
  const members = new Set(faceIds);
  return families
    .flatMap((f) => {
      const faces = f.faces.filter((x) => members.has(x.id));
      if (!faces.length) return [];
      return [{ name: f.name, faces, face: leadFace(faces, f.representative), styles: stylesLabel(faces) }];
    })
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }));
}

/** The family's usual style if the collection has it, or the nearest to regular. */
function leadFace(faces: FaceSummary[], representative: string): FaceSummary {
  const far = (f: FaceSummary) => (f.italic ? 1000 : 0) + Math.abs(f.weight - 400);
  return faces.find((f) => f.id === representative) ?? [...faces].sort((a, b) => far(a) - far(b))[0]!;
}

function stylesLabel(faces: FaceSummary[]): string {
  if (faces.every((f) => f.variable)) return 'Variable';
  const names = [...new Set(faces.map((f) => f.subfamily))];
  return names.length <= 2 ? names.join(', ') : `${names.length} styles`;
}

const plural = (n: number, one: string) => `${n.toLocaleString()} ${n === 1 ? one : `${one}s`}`;

/** "12 fonts". */
export const fontCount = (n: number) => plural(n, 'font');

export const googleLink = (family: string) =>
  `https://fonts.google.com/specimen/${encodeURIComponent(family).replace(/%20/g, '+')}`;

/** The collection as text to paste: one font to a line, with where to get it. */
export function shareList(name: string, families: SharedFamily[], onGoogle: ReadonlySet<string>): string {
  const lines = families.map((f) => {
    const styles = [...new Set(f.faces.map((x) => x.subfamily))].join(', ');
    return `- ${f.name} (${styles})${onGoogle.has(f.name) ? ` ${googleLink(f.name)}` : ''}`;
  });
  return [`${name} (${fontCount(families.length)})`, '', ...lines].join('\n') + '\n';
}

/** Least height a font's row may have, in picture pixels. */
const MIN_ROW = 96;
const MARGIN = 84;
const HEAD = 100;
const FOOT = 72;

export interface Layout {
  rows: number;
  row: number;
  top: number;
  /** Fonts there was no room for. */
  more: number;
}

/** How many of `n` fonts a picture shows, and where their rows go. */
export function layoutRows(shape: ShareShape, n: number): Layout {
  const { height, inset } = SHAPES[shape];
  const top = inset + HEAD;
  const room = height - inset - FOOT - top;
  const rows = Math.min(n, Math.floor(room / MIN_ROW));
  return { rows, row: rows ? room / rows : 0, top, more: n - rows };
}

/** The most fonts any shape shows: no more than this need loading. */
export const MAX_SHOWN = Math.max(...(Object.keys(SHAPES) as ShareShape[]).map((s) => layoutRows(s, 1000).rows));

// -- fonts for the canvas ------------------------------------------------------

/** What the picture sets a font in: its name, or its own characters if it can't spell that. */
export function specimenText(name: string, coverage: [number, number][]): string {
  const has = (c: number) => coverage.some(([a, b]) => c >= a && c <= b);
  if ([...name].every((ch) => ch === ' ' || has(ch.codePointAt(0)!))) return name;
  const out: string[] = [];
  for (const [a, b] of coverage) {
    for (let c = Math.max(a, 0x21); c <= b && out.length < 7; c++) {
      const ch = String.fromCodePoint(c);
      if (/[\p{L}\p{S}\p{Co}]/u.test(ch)) out.push(ch);
    }
  }
  return out.join('');
}

/** An axis's default from a face's `variation`: `"wght" 400, "wdth" 100`. */
export function defaultAxis(variation: string | null, tag: string): number | null {
  const m = variation?.match(new RegExp(`"${tag}"\\s+(-?[\\d.]+)`));
  return m ? Number(m[1]) : null;
}

export interface CardFont {
  css: FontFace;
  /** The canvas font shorthand, less its size. */
  weight: string;
  text: string;
}

/**
 * Load a face for the canvas. A canvas can't pin variable axes as the app's
 * specimens do, and would set every variable font at weight 400. Declaring the
 * face at exactly its default weight and width gives its default instance.
 */
export async function loadCardFont(f: SharedFamily, url: string, coverage: [number, number][]): Promise<CardFont> {
  const text = specimenText(f.name, coverage);
  if (!text) throw new Error('nothing to show');
  const wght = defaultAxis(f.face.variation, 'wght');
  const wdth = defaultAxis(f.face.variation, 'wdth');
  const weight = String(wght === null ? 400 : Math.min(1000, Math.max(1, wght)));
  const css = new FontFace(`share-${f.face.id.slice(0, 16)}`, `url("${url}")`, {
    weight,
    ...(wdth !== null && { stretch: `${wdth}%` }),
  });
  await css.load();
  document.fonts.add(css);
  return { css, weight, text };
}

// -- drawing -------------------------------------------------------------------

const UI = 'system-ui, -apple-system, "Segoe UI", Cantarell, Ubuntu, sans-serif';

/** Shorten text to a width, with an ellipsis. */
function clip(ctx: CanvasRenderingContext2D, text: string, width: number): string {
  if (ctx.measureText(text).width <= width) return text;
  const chars = [...text];
  while (chars.length && ctx.measureText(chars.join('').trimEnd() + '…').width > width) chars.pop();
  return chars.join('').trimEnd() + '…';
}

export function drawCard(
  canvas: HTMLCanvasElement,
  o: {
    name: string;
    /** Fonts that loaded, in order. */
    families: { family: SharedFamily; font: CardFont }[];
    /** Fonts in the collection, shown or not. */
    total: number;
    shape: ShareShape;
    colour: ShareColour;
  },
) {
  const { width, height, inset } = SHAPES[o.shape];
  const { paper, ink } = COLOURS.find((c) => c.id === o.colour) ?? COLOURS[0];
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d')!;
  const inner = width - MARGIN * 2;
  ctx.fillStyle = paper;
  ctx.fillRect(0, 0, width, height);
  ctx.fillStyle = ink;
  ctx.textBaseline = 'alphabetic';

  // Heading: small, in the app's own plain type. The fonts are the picture.
  const quiet = `400 28px ${UI}`;
  ctx.font = quiet;
  ctx.globalAlpha = 0.75;
  const counted = fontCount(o.total);
  const countWidth = ctx.measureText(counted).width;
  ctx.textAlign = 'right';
  ctx.fillText(counted, width - MARGIN, inset + 32);
  ctx.textAlign = 'left';
  ctx.globalAlpha = 1;
  ctx.font = `600 38px ${UI}`;
  ctx.fillText(clip(ctx, o.name, inner - countWidth - 40), MARGIN, inset + 32);
  ctx.fillRect(MARGIN, inset + 60, inner, 3);

  const { rows, row, top } = layoutRows(o.shape, o.families.length);
  for (const [i, { family, font }] of o.families.slice(0, rows).entries()) {
    const y = top + i * row;

    // Styles at the right, or the name when the font can't spell it.
    ctx.font = quiet;
    const label = clip(ctx, font.text === family.name ? family.styles : family.name, 300);
    const labelWidth = ctx.measureText(label).width;

    // The font: one size for all, smaller only where it wouldn't fit.
    const set = (size: number) => (ctx.font = `${font.weight} ${size}px "${font.css.family}"`);
    let size = Math.min(row * 0.8, 180);
    set(size);
    let m = ctx.measureText(font.text);
    const wide = m.actualBoundingBoxRight + Math.max(0, m.actualBoundingBoxLeft);
    const tall = m.actualBoundingBoxAscent + m.actualBoundingBoxDescent;
    size *= Math.min(1, (inner - labelWidth - 40) / wide, (row - 4) / tall);
    set(size);
    m = ctx.measureText(font.text);
    // On a shared baseline, moved only where tall strokes would leave the row.
    const lowest = y + row - 2 - m.actualBoundingBoxDescent;
    const highest = y + 2 + m.actualBoundingBoxAscent;
    const baseline = Math.max(highest, Math.min(lowest, y + row / 2 + size * 0.3));
    ctx.fillText(font.text, MARGIN + Math.max(0, m.actualBoundingBoxLeft), baseline);

    ctx.font = quiet;
    ctx.globalAlpha = 0.75;
    ctx.textAlign = 'right';
    ctx.fillText(label, width - MARGIN, baseline);
    ctx.textAlign = 'left';
    ctx.globalAlpha = 1;
  }

  // Footer, on the last line whatever the rows need.
  const foot = height - inset;
  ctx.globalAlpha = 0.75;
  ctx.font = quiet;
  const more = o.total - rows;
  if (more > 0) ctx.fillText(rows ? `and ${more.toLocaleString()} more` : '', MARGIN, foot);
  ctx.textAlign = 'right';
  ctx.fillText('Font Manager', width - MARGIN, foot);
  ctx.textAlign = 'left';
  ctx.globalAlpha = 1;
}
