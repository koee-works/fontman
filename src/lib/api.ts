// Typed wrappers over the Tauri commands in src-tauri/src/lib.rs.
// Field names mirror the Rust DTOs, which serialize camelCase.

import { invoke } from '@tauri-apps/api/core';

export type FontFormat = 'truetype' | 'opentype' | 'collection' | 'unsupported';
export type FamilyActivation = 'none' | 'partial' | 'all';

/** The app's version, and where its data and backups are. */
export interface AppInfo {
  version: string;
  /** Set on the first launch after an update: the version before. */
  updatedFrom: string | null;
  backupsDir: string;
  dataDir: string;
  /** False for Linux .deb/.rpm installs, which update another way. */
  canSelfUpdate: boolean;
}

export interface FaceSummary {
  id: string;
  subfamily: string;
  fullName: string | null;
  postscriptName: string | null;
  weight: number;
  width: number;
  italic: boolean;
  variable: boolean;
  format: FontFormat;
  active: boolean;
  installed: boolean;
  /** Approximate bytes held once loaded, for the preview memory budget. */
  bytes: number;
  /** Pins every axis to its default; null for static faces. */
  variation: string | null;
  /** File modification time, Unix seconds. */
  modified: number;
  /** Variation axis tags, such as "wght". */
  axes: string[];
  /** The wght axis range of a variable face. */
  weightRange: [number, number] | null;
}

export interface FamilySummary {
  name: string;
  activation: FamilyActivation;
  representative: string;
  variable: boolean;
  monospaced: boolean;
  installed: boolean;
  /** Google's category names, plus "symbols"; null when the font doesn't say. */
  category: string | null;
  /** Writing systems any style covers, by Google's subset names. */
  scripts: string[];
  /** OpenType feature tags any style has. */
  features: string[];
  faces: FaceSummary[];
}

export interface RootInfo {
  path: string;
  installed: boolean;
  exists: boolean;
}

export interface LibraryStatus {
  roots: RootInfo[];
  faceCount: number;
  activeCount: number;
  duplicateFiles: number;
  scanning: boolean;
  platform: string;
  watch: WatchStatus;
}

export interface WatchStatus {
  enabled: boolean;
  /** Library folders being watched right now. */
  folders: number;
  error: string | null;
}

export interface ScanProgress {
  seen: number;
  toRead: number;
  read: number;
}

export interface ScanSummary {
  filesSeen: number;
  filesParsed: number;
  filesSkipped: number;
  facesIndexed: number;
  removed: number;
  /** Files gone from disk, including duplicate copies. */
  filesRemoved: number;
  failures: { path: string; error: string }[];
}

/** What became of files dropped on the window. */
export interface AddReport {
  /** Folders newly in the library, where they are. */
  folders: string[];
  /** Files that were already in a library folder. */
  inPlace: number;
  /** Files copied into the app's own folder. */
  copied: number;
  /** Fonts the library already had. */
  known: number;
  /** Files left out because the archive's variable font covers them. */
  staticSkipped: number;
  /** WOFF and WOFF2 files, which the app can't use. */
  webFonts: number;
  failures: { name: string; error: string }[];
}

/** What an imported library file held. */
export interface ImportedData {
  tags: number;
  collections: number;
  pairings: number;
  /** Styles in its collections that aren't in this library. */
  missingStyles: number;
  /** False when everything in it was already here. */
  changed: boolean;
  /** For one shared collection, the collection here that it became. */
  shared: number | null;
}

export interface VariationAxis {
  tag: string;
  min: number;
  default: number;
  max: number;
  name: string | null;
  hidden: boolean;
}

/** An OpenType feature, with the designer's name for stylistic sets and
 *  character variants, and the characters a variant changes. */
export interface FontFeature {
  tag: string;
  name: string | null;
  chars: string[];
}

/** A face's vertical metrics, in font units. */
export interface FontMetrics {
  unitsPerEm: number;
  ascender: number;
  descender: number;
  lineGap: number;
  xHeight: number | null;
  capHeight: number | null;
  /** The heights were measured from H and x; the font doesn't state them. */
  measured: boolean;
}

/** One character's glyph: path data in font units (y up), its points, handles and spacing. */
export interface GlyphOutline {
  ch: string;
  glyphId: number | null;
  name: string | null;
  advance: number;
  lsb: number;
  bbox: [number, number, number, number] | null;
  d: string;
  onCurve: [number, number][];
  offCurve: [number, number][];
  handles: [number, number, number, number][];
  contours: number;
}

export interface Outlines {
  metrics: FontMetrics;
  glyphs: GlyphOutline[];
}

/** Why a face can't be shown; see font-core's health.rs. */
export interface FaceHealth {
  kind: 'ok' | 'missing' | 'unreadable' | 'unsupported' | 'damaged';
  path: string;
  folder: string | null;
  detail: string | null;
}

export interface FaceDetail {
  faceId: string;
  filePath: string;
  faceIndex: number;
  fileSize: number;
  postscriptName: string | null;
  family: string;
  subfamily: string;
  legacyFamily: string;
  legacySubfamily: string;
  fullName: string | null;
  version: string | null;
  weight: number;
  width: number;
  italic: boolean;
  oblique: boolean;
  monospaced: boolean;
  isVariable: boolean;
  axes: VariationAxis[];
  format: FontFormat;
  unitsPerEm: number;
  glyphCount: number;
  codepointCount: number;
  active: boolean;
  installed: boolean;
  cssFamily: string;
}

export interface ToggleResult {
  id: string;
  ok: boolean;
  error: string | null;
}

export interface Conflict {
  postscriptName: string;
  faceIds: string[];
}

export interface ConflictReport {
  active: Conflict[];
  library: Conflict[];
}

export type KeyStorage = 'keychain' | 'file';

export interface GoogleSettings {
  keySaved: boolean;
  /** Last four characters only; the key itself never reaches the UI. */
  keyEnding: string | null;
  storage: KeyStorage | null;
  catalogFamilies: number | null;
  catalogFetchedAt: number | null;
  downloadFolder: string;
}

export interface SaveKeyResult {
  settings: GoogleSettings;
  verified: boolean;
  warning: string | null;
}

export type GoogleStatus = 'available' | 'downloaded' | 'update';

export interface GoogleFamilySummary {
  family: string;
  category: string;
  styles: number;
  variable: boolean;
  axes: string[];
  scripts: number;
  /** Google's subset names, such as "latin" or "cyrillic-ext". */
  subsets: string[];
  italic: boolean;
  /** Lightest and heaviest weight available. */
  weightRange: [number, number];
  /** Google's tag paths, such as "/Sans/Humanist". */
  tags: string[];
  /** Position in Google's popularity order, from 0. */
  rank: number;
  version: string;
  lastModified: string;
  status: GoogleStatus;
  /** The library family it was indexed as, once downloaded. */
  library: string | null;
}

export interface CatalogView {
  families: GoogleFamilySummary[];
  fetchedAt: number;
  stale: string | null;
}

export interface DownloadResult {
  family: string;
  ok: boolean;
  error: string | null;
}

export interface DownloadProgress {
  family: string;
  done: number;
  total: number;
}

export interface Collection {
  id: number;
  name: string;
  /** Members currently in the library, oldest first. */
  faceIds: string[];
  /** Families an imported file put in it that aren't in the library. */
  missing: string[];
}

export interface Pairing {
  id: number;
  name: string;
  /** The style viewer's settings, as JSON. */
  settings: string;
  updatedAt: number;
}

export type ExportKind = 'css' | 'json';

/** An imported Zed theme family, as stored by the app. */
export interface UserTheme {
  file: string;
  family: import('./themes/zed').ZedFamily;
}

export interface Tag {
  id: number;
  name: string;
  /** Tagged families by lowercased name, including any not in the library now. */
  families: string[];
  /** Google's group for an imported tag, such as "Sans". */
  group: string | null;
  source: 'user' | 'google';
}

export interface GoogleTagStatus {
  enabled: boolean;
  /** 1–100: how strongly Google must rate a tag for it to apply. */
  minWeight: number;
  importedAt: number | null;
  /** Imported tags in use, and the families they're on. */
  tags: number;
  families: number;
  keySaved: boolean;
}

export interface DuplicateCopy {
  path: string;
  modified: number;
  /** The copy the app previews and activates from. */
  inUse: boolean;
  /** In a system font folder; can't be trashed here. */
  installed: boolean;
  /** An active style is registered from this file. */
  active: boolean;
  exists: boolean;
}

export interface DuplicateGroup {
  contentHash: string;
  fileSize: number;
  /** "Family Style" for each face in the file. */
  faces: string[];
  copies: DuplicateCopy[];
}

export interface TrashReport {
  results: { path: string; ok: boolean; error: string | null }[];
  groups: DuplicateGroup[];
}

export interface CommandStatus {
  state: 'ready' | 'available' | 'notOnPath' | 'taken' | 'missing';
  path: string | null;
  removable: boolean;
}

export const api = {
  libraryStatus: () => invoke<LibraryStatus>('library_status'),
  /** Whole library (incremental), or one folder (re-reads every file in it). */
  scanLibrary: (opts: { full?: boolean; folder?: string } = {}) =>
    invoke<ScanSummary>('scan_library', { full: opts.full ?? false, folder: opts.folder ?? null }),
  addRoot: (path: string) => invoke<void>('add_root', { path }),
  /** Returns how many styles left the library. Refused while any are active. */
  removeRoot: (path: string) => invoke<number>('remove_root', { path }),
  /** Adds folders where they are; copies fonts and ZIPs' fonts in. Scan afterwards. */
  addDropped: (paths: string[]) => invoke<AddReport>('add_dropped', { paths }),
  listFamilies: () => invoke<FamilySummary[]>('list_families'),
  faceDetail: (id: string) => invoke<FaceDetail>('face_detail', { id }),
  faceHealth: (id: string) => invoke<FaceHealth | null>('face_health', { id }),
  faceCoverage: (id: string) => invoke<[number, number][]>('face_coverage', { id }),
  /** The OpenType features a face offers, read from its file. */
  faceFeatures: (id: string) => invoke<FontFeature[]>('face_features', { id }),
  /** Outlines of up to 32 characters, and the face's vertical metrics. */
  glyphOutlines: (id: string, text: string, axes: [string, number][] = []) =>
    invoke<Outlines>('glyph_outlines', { id, text, axes }),
  setFacesActive: (ids: string[], active: boolean) =>
    invoke<ToggleResult[]>('set_faces_active', { ids, active }),
  conflicts: () => invoke<ConflictReport>('conflicts'),

  appInfo: () => invoke<AppInfo>('app_info'),
  googleSettings: () => invoke<GoogleSettings>('google_settings'),
  /** Checks the key with Google before saving; a rejected key is not saved. */
  saveGoogleKey: (key: string) => invoke<SaveKeyResult>('save_google_key', { key }),
  removeGoogleKey: () => invoke<GoogleSettings>('remove_google_key'),
  googleCatalog: (refresh = false) => invoke<CatalogView>('google_catalog', { refresh }),
  googleDownload: (families: string[], activate = false) =>
    invoke<DownloadResult[]>('google_download', { families, activate }),

  listCollections: () => invoke<Collection[]>('list_collections'),
  createCollection: (name: string, faceIds: string[] = []) =>
    invoke<Collection>('create_collection', { name, faceIds }),
  renameCollection: (id: number, name: string) => invoke<void>('rename_collection', { id, name }),
  /** The collection only; its fonts stay in the library. */
  deleteCollection: (id: number) => invoke<void>('delete_collection', { id }),
  setCollectionMembers: (id: number, faceIds: string[], member: boolean) =>
    invoke<Collection>('set_collection_members', { id, faceIds, member }),

  listPairings: () => invoke<Pairing[]>('list_pairings'),
  /** Create (id null) or overwrite. */
  savePairing: (id: number | null, name: string, settings: object) =>
    invoke<Pairing>('save_pairing', { id, name, settings }),
  deletePairing: (id: number) => invoke<void>('delete_pairing', { id }),
  listTags: () => invoke<Tag[]>('list_tags'),
  createTag: (name: string, families: string[] = []) => invoke<Tag>('create_tag', { name, families }),
  renameTag: (id: number, name: string) => invoke<void>('rename_tag', { id, name }),
  deleteTag: (id: number) => invoke<void>('delete_tag', { id }),
  setTagFamilies: (id: number, families: string[], tagged: boolean) =>
    invoke<Tag>('set_tag_families', { id, families, tagged }),

  googleTagsStatus: () => invoke<GoogleTagStatus>('google_tags_status'),
  /** Imports Google's tags and keeps them up to date. May fetch the catalog. */
  importGoogleTags: (minWeight: number) => invoke<GoogleTagStatus>('import_google_tags', { minWeight }),
  /** Removes every imported tag; your own tags stay. */
  removeGoogleTags: () => invoke<GoogleTagStatus>('remove_google_tags'),

  duplicateGroups: () => invoke<DuplicateGroup[]>('duplicate_groups'),
  /** Moves copies to the Trash. Refuses system fonts, copies in use by an active style, and last copies. */
  trashDuplicates: (paths: string[]) => invoke<TrashReport>('trash_duplicates', { paths }),

  /** Tags, collections and pairings, through a save dialog. Null if cancelled. */
  exportLibraryData: (fileName: string) => invoke<string | null>('export_library_data', { fileName }),
  /** Adds an exported file's contents, through an open dialog. Null if cancelled. */
  importLibraryData: () => invoke<ImportedData | null>('import_library_data'),
  importDroppedData: (path: string) => invoke<ImportedData>('import_dropped_data', { path }),
  /** One collection for another user, through a save dialog. Null if cancelled. */
  exportCollection: (id: number, fileName: string) =>
    invoke<string | null>('export_collection', { id, fileName }),
  /** Stops waiting for the fonts an imported collection is missing. */
  forgetMissing: (id: number) => invoke<void>('forget_missing', { id }),

  /** Saves a PNG (base64) through a save dialog. Null if cancelled. */
  savePicture: (fileName: string, png: string) => invoke<string | null>('save_picture', { fileName, png }),
  copyPicture: (png: string) => invoke<void>('copy_picture', { png }),
  copyText: (text: string) => invoke<void>('copy_text', { text }),
  /** Which of these families Google Fonts lists. Needs no key or network. */
  onGoogleFonts: (families: string[]) => invoke<string[]>('on_google_fonts', { families }),

  /** Whether `fontman` works in a terminal. */
  commandStatus: () => invoke<CommandStatus>('command_status'),
  /** Set the command up where terminals look, or remove it. */
  setCommand: (on: boolean) => invoke<CommandStatus>('set_command', { on }),

  listUserThemes: () => invoke<UserTheme[]>('list_user_themes'),
  /** Opens a file dialog; resolves to the imported family, or null if cancelled. */
  importZedTheme: () => invoke<UserTheme | null>('import_zed_theme'),
  removeUserTheme: (file: string) => invoke<void>('remove_user_theme', { file }),

  setWatching: (enabled: boolean) => invoke<WatchStatus>('set_watching', { enabled }),

  /** Opens a native save dialog. Resolves to the saved path, or null if cancelled. */
  saveTextFile: (kind: ExportKind, fileName: string, contents: string) =>
    invoke<string | null>('save_text_file', { kind, fileName, contents }),
};
