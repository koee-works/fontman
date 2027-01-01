<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { describePaths, isDataFile } from './dropped';
  import Icon from './ui/Icon.svelte';

  // Files dragged in from the desktop, anywhere on the window. Dragging
  // families inside the app uses pointer events (lib/drag.ts), so the two
  // never meet.
  let { onFiles }: { onFiles: (paths: string[]) => void } = $props();

  let over = $state<string[]>([]);

  onMount(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload: e }) => {
      if (e.type === 'enter') over = e.paths;
      else if (e.type === 'leave') over = [];
      else if (e.type === 'drop') {
        over = [];
        if (e.paths.length) onFiles(e.paths);
      }
    });
    return () => void unlisten.then((f) => f());
  });
</script>

{#if over.length}
  <div class="drop" role="status">
    <div class="card">
      <Icon name="folder-plus" size={24} />
      <p class="title">Drop to add {describePaths(over)}</p>
      <p class="help">
        {#if over.every(isDataFile)}
          Its collections are added to yours. Nothing you have is changed.
        {:else}
          Fonts and ZIP files are copied into your library. Folders stay where they are.
        {/if}
      </p>
    </div>
  </div>
{/if}

<style>
  .drop {
    position: fixed;
    inset: 0;
    z-index: var(--z-drag);
    display: grid;
    place-items: center;
    padding: var(--s-5);
    background: var(--overlay);
    pointer-events: none;
  }
  .card {
    display: grid;
    justify-items: center;
    gap: var(--s-2);
    max-width: 44ch;
    padding: var(--s-5);
    text-align: center;
    color: var(--ink);
    background: var(--raised);
    border: 1px solid var(--cyan-solid);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
  }
  p {
    margin: 0;
  }
  .title {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .help {
    color: var(--muted);
  }
</style>
