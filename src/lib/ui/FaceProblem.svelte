<script lang="ts">
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import { issueActions, type FaceIssue } from '../face-health.svelte';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  // Why a font can't be shown, and what to do about it. The same wording in
  // the list, the inspector and the outlines panel. `compact` fits a list row:
  // the title and the actions on one line, the explanation in a tooltip.
  interface Props {
    issue: FaceIssue;
    compact?: boolean;
    /** Opens the font in the inspector, from a list row. */
    onOpen?: () => void;
  }
  let { issue, compact = false, onOpen }: Props = $props();

  let busy = $state(false);
  const canRescan = $derived(issue.kind !== 'unsupported' && issue.kind !== 'engine');
  // A missing file can't be revealed; its folder can.
  const revealTarget = $derived(issue.kind === 'missing' || issue.kind === 'gone' ? issue.folder : issue.path);

  async function rescan() {
    busy = true;
    try {
      await issueActions.rescan(issue.folder);
    } finally {
      busy = false;
    }
  }
</script>

<div class="problem" class:compact role="status" title={compact ? issue.hint : undefined}>
  <span class="icon"><Icon name="warning" size={compact ? 14 : 16} /></span>
  <div class="text">
    <p class="title">{issue.title}</p>
    {#if !compact}
      <p class="hint">{issue.hint}</p>
      {#if issue.path}<p class="path" title={issue.path}>{issue.path}</p>{/if}
      {#if issue.detail}
        <details>
          <summary>Technical details</summary>
          <code>{issue.detail}</code>
        </details>
      {/if}
    {/if}
  </div>
  <div class="actions">
    {#if onOpen}
      <Button size="sm" variant="ghost" onclick={onOpen}>Details</Button>
    {/if}
    {#if canRescan}
      <Button size="sm" variant="soft" icon="refresh" disabled={busy} onclick={rescan}>
        {busy ? 'Rescanning…' : 'Rescan'}
      </Button>
    {/if}
    {#if revealTarget}
      <Button size="sm" variant="ghost" icon="reveal" onclick={() => revealItemInDir(revealTarget!).catch(() => {})}>
        Show in folder
      </Button>
    {/if}
  </div>
</div>

<style>
  .problem {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--s-2) var(--s-3);
    padding: var(--s-3) var(--s-4);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--sheet);
    font-family: var(--ui);
    font-size: var(--text-2);
    color: var(--ink);
    text-align: left;
  }
  .problem.compact {
    align-items: center;
    padding: var(--s-1) var(--s-2);
    border: 0;
    background: none;
  }
  .icon {
    display: grid;
    place-items: center;
    flex: none;
    height: 20px;
    color: var(--amber);
  }
  .text {
    flex: 1 1 220px;
    min-width: 0;
  }
  .compact .text {
    flex: 0 1 auto;
  }
  p {
    margin: 0;
  }
  .title {
    font-weight: 500;
    line-height: 20px;
  }
  .hint {
    margin-top: var(--s-1);
    color: var(--muted);
    max-width: 60ch;
  }
  .path {
    margin-top: var(--s-1);
    color: var(--muted);
    font-size: var(--text-1);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  details {
    margin-top: var(--s-2);
    font-size: var(--text-1);
    color: var(--muted);
  }
  code {
    display: block;
    margin-top: var(--s-1);
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1);
    flex: none;
  }
</style>
