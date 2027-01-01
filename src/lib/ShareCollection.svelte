<script lang="ts">
  import { Dialog } from 'bits-ui';
  import { untrack } from 'svelte';
  import { api, type FamilySummary } from './api';
  import { fontUrl } from './fonts';
  import {
    COLOURS,
    MAX_SHOWN,
    SHAPES,
    drawCard,
    loadCardFont,
    shareList,
    sharedFamilies,
    type CardFont,
    type ShareColour,
    type ShareShape,
  } from './share';
  import { fileStem } from './viewer/export';
  import Button from './ui/Button.svelte';
  import Icon from './ui/Icon.svelte';
  import Segmented from './ui/Segmented.svelte';

  // A collection as a picture, a list, or a file for another user of the app.
  interface Props {
    open: boolean;
    id: number;
    name: string;
    faceIds: string[];
    families: FamilySummary[];
  }
  let { open = $bindable(), id, name, faceIds, families }: Props = $props();

  const SHAPE_KEY = 'share-shape';
  const COLOUR_KEY = 'share-colour';
  const stored = <T extends string>(key: string, allowed: readonly T[], fallback: T): T => {
    try {
      const v = localStorage.getItem(key) as T | null;
      return v && allowed.includes(v) ? v : fallback;
    } catch {
      return fallback;
    }
  };
  const store = (key: string, value: string) => {
    try {
      localStorage.setItem(key, value);
    } catch {
      /* not persisted; still used for this session */
    }
  };
  const shapes = Object.keys(SHAPES) as ShareShape[];
  let shape = $state(stored(SHAPE_KEY, shapes, 'square'));
  let colour = $state<ShareColour>(stored(COLOUR_KEY, COLOURS.map((c) => c.id), 'yellow'));

  const shared = $derived(open ? sharedFamilies(families, faceIds) : []);
  /** What's in it, as one value: a rescan that changes nothing mustn't reload. */
  const key = $derived(shared.map((f) => f.face.id).join());

  let canvas = $state<HTMLCanvasElement | null>(null);
  let loaded = $state.raw<{ id: string; font: CardFont }[] | null>(null);
  let failed = $state.raw<string[]>([]);
  let onGoogle = $state.raw<ReadonlySet<string>>(new Set());
  let said = $state<{ tone: 'info' | 'error'; text: string } | null>(null);
  let busy = $state(false);

  // Load the fonts the picture can show; they go when the dialog does.
  $effect(() => {
    if (!key) return;
    const wanted = untrack(() => shared);
    let gone = false;
    const held: FontFace[] = [];
    loaded = null;
    failed = [];
    said = null;
    void (async () => {
      const ok: { id: string; font: CardFont }[] = [];
      const bad: string[] = [];
      // A font that won't load gives its place to the next one.
      for (let at = 0; at < wanted.length && ok.length < MAX_SHOWN && !gone; ) {
        const batch = wanted.slice(at, at + MAX_SHOWN - ok.length);
        at += batch.length;
        const got = await Promise.allSettled(
          batch.map(async (f) => loadCardFont(f, fontUrl(f.face.id), await api.faceCoverage(f.face.id))),
        );
        got.forEach((r, i) => {
          if (r.status === 'rejected') return bad.push(batch[i]!.name);
          held.push(r.value.css);
          ok.push({ id: batch[i]!.face.id, font: r.value });
        });
      }
      if (gone) return held.forEach((f) => document.fonts.delete(f));
      loaded = ok;
      failed = bad;
    })();
    void api
      .onGoogleFonts(wanted.map((f) => f.name))
      .then((names) => {
        if (!gone) onGoogle = new Set(names);
      })
      .catch(() => {});
    return () => {
      gone = true;
      held.forEach((f) => document.fonts.delete(f));
    };
  });

  $effect(() => {
    if (!canvas || !loaded) return;
    const byId = new Map(shared.map((f) => [f.face.id, f]));
    const list = loaded.flatMap(({ id, font }) => {
      const family = byId.get(id);
      return family ? [{ family, font }] : [];
    });
    drawCard(canvas, { name, families: list, total: shared.length, shape, colour });
  });

  const list = $derived(shareList(name, shared, onGoogle));

  async function act(run: () => Promise<string | null>) {
    busy = true;
    said = null;
    try {
      const text = await run();
      if (text) said = { tone: 'info', text };
    } catch (e) {
      said = { tone: 'error', text: String(e) };
    } finally {
      busy = false;
    }
  }
  const png = () => canvas!.toDataURL('image/png').replace(/^data:image\/png;base64,/, '');
  const copyPicture = () =>
    act(async () => {
      await api.copyPicture(png());
      return 'Picture copied. Paste it into a message or document.';
    });
  const savePicture = () =>
    act(async () => {
      const path = await api.savePicture(`${fileStem(name)}-fonts.png`, png());
      return path ? `Saved to ${path.split(/[\\/]/).pop()}.` : null;
    });
  const copyList = () =>
    act(async () => {
      await api.copyText(list);
      return 'List copied.';
    });

  const saveFile = () =>
    act(async () => {
      const path = await api.exportCollection(id, `${fileStem(name)}-collection.json`);
      return path ? `Saved to ${path.split(/[\\/]/).pop()}.` : null;
    });

  const alt = $derived(`Picture of ${name}: ${shared.slice(0, MAX_SHOWN).map((f) => f.name).join(', ')}`);
</script>

<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay class="fm-overlay" />
    <Dialog.Content
      class="fm-dialog fm-share"
      onOpenAutoFocus={(e) => {
        // The window, not its Close button: the picture is what to look at.
        e.preventDefault();
        document.querySelector<HTMLElement>('.fm-share')?.focus();
      }}
    >
      <header>
        <Dialog.Title class="fm-dialog-title">Share {name}</Dialog.Title>
        <Dialog.Close class="fm-icon-btn" aria-label="Close"><Icon name="x" /></Dialog.Close>
      </header>
      <div class="body">
        <div class="stage">
          <canvas bind:this={canvas} class:ready={loaded}>{alt}</canvas>
          {#if !loaded}<p class="wait">Loading the fonts…</p>{/if}
        </div>
        <div class="side">
          <section>
            <h3>Picture</h3>
            <Segmented
              label="Shape"
              items={shapes.map((s) => ({ value: s, label: SHAPES[s].label }))}
              value={shape}
              onValueChange={(v) => {
                shape = v;
                said = null;
                store(SHAPE_KEY, v);
              }}
            />
            <fieldset class="swatches">
              <legend>Background</legend>
              {#each COLOURS as c (c.id)}
                <label title={c.label} style:--paper={c.paper}>
                  <input
                    type="radio"
                    name="share-colour"
                    value={c.id}
                    checked={colour === c.id}
                    aria-label={c.label}
                    onchange={() => {
                      colour = c.id;
                      said = null;
                      store(COLOUR_KEY, c.id);
                    }}
                  />
                </label>
              {/each}
            </fieldset>
            <div class="actions">
              <Button variant="solid" tone="accent" icon="copy" disabled={busy || !loaded?.length} onclick={copyPicture}>Copy picture</Button>
              <Button disabled={busy || !loaded?.length} onclick={savePicture}>Save picture…</Button>
            </div>
            {#if failed.length}
              <p class="help">
                Left out of the picture because {failed.length === 1 ? "it wouldn't" : "they wouldn't"} load: {failed.join(', ')}.
              </p>
            {/if}
          </section>
          <section class="list">
            <h3 id="share-list">List</h3>
            <textarea readonly rows="5" wrap="off" value={list} aria-labelledby="share-list"></textarea>
            <div class="actions">
              <Button icon="copy" disabled={busy} onclick={copyList}>Copy list</Button>
            </div>
          </section>
          <section>
            <h3>For Font Manager users</h3>
            <p class="help">
              They drop this file on their window to get the collection, and see which fonts they
              need. The font files aren't included.
            </p>
            <Button icon="export" disabled={busy} onclick={saveFile}>Save collection file…</Button>
          </section>
          <p class="said" class:error={said?.tone === 'error'} role="status">{said?.text ?? ''}</p>
        </div>
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.fm-dialog.fm-share) {
    display: flex;
    flex-direction: column;
    width: min(860px, calc(100vw - 32px));
    max-height: calc(100vh - 32px);
  }
  :global(.fm-dialog.fm-share:focus-visible) {
    outline: none;
  }
  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--s-3);
  }
  header :global(.fm-dialog-title) {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: var(--s-6);
    min-height: 0;
    margin-top: var(--s-2);
    overflow-y: auto;
  }
  /* A fixed stage, so changing shape doesn't move the controls. */
  .stage {
    display: grid;
    place-items: center;
    height: min(520px, calc(100vh - 140px));
    padding: var(--s-4);
    border-radius: var(--r-2);
    background: var(--lightbox);
  }
  canvas {
    grid-area: 1 / 1;
    min-width: 0;
    max-width: 100%;
    max-height: min(488px, calc(100vh - 172px));
    box-shadow: 0 1px 4px rgb(0 0 0 / 0.16);
    visibility: hidden;
  }
  canvas.ready {
    visibility: visible;
  }
  .wait {
    grid-area: 1 / 1;
    margin: 0;
    color: var(--muted);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    min-width: 0;
  }
  section {
    display: grid;
    justify-items: start;
    gap: var(--s-3);
  }
  h3 {
    margin: 0;
    font-size: var(--text-2);
    font-weight: var(--weight-strong);
  }
  .swatches {
    display: flex;
    gap: var(--s-3);
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: var(--s-2);
    padding: 0;
    color: var(--muted);
    font-size: var(--text-1);
  }
  .swatches input {
    appearance: none;
    display: block;
    width: 28px;
    height: 28px;
    margin: 0;
    border: 1px solid var(--line);
    border-radius: var(--r-full);
    background: var(--paper);
    cursor: pointer;
  }
  .swatches input:checked {
    box-shadow:
      0 0 0 2px var(--raised),
      0 0 0 4px var(--cyan);
  }
  .swatches input:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 5px;
  }
  .actions {
    display: flex;
    gap: var(--s-2);
  }
  .list {
    justify-items: stretch;
  }
  textarea {
    resize: none;
    padding: var(--s-2) var(--s-3);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--sheet);
    color: var(--ink);
    font: var(--text-1) / 1.6 var(--mono);
  }
  .help,
  .said {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-1);
    line-height: 1.5;
  }
  .said {
    min-height: 1.5em;
    /* In view even where a short window scrolls. */
    position: sticky;
    bottom: 0;
    background: var(--raised);
    color: var(--ink);
  }
  .said.error {
    color: var(--red);
  }
  @media (max-width: 720px) {
    .body {
      grid-template-columns: minmax(0, 1fr);
    }
    .stage {
      height: 320px;
    }
    canvas {
      max-height: 288px;
    }
  }
</style>
