<script lang="ts">
  import { ACTION_MS, notices, PLAIN_MS, type Notice } from '../notices.svelte';
  import Button from './Button.svelte';
  import Icon, { type IconName } from './Icon.svelte';

  // The app's messages (lib/notices.svelte.ts), floating over the bottom of
  // the main pane. Passing messages leave by themselves, but wait while the
  // pointer or focus is on them; problems stay until dismissed.
  interface Props {
    /** Space to leave below, such as the selection bar's height. */
    lift?: number;
  }
  let { lift = 0 }: Props = $props();

  const icons: Record<string, IconName> = { info: 'info', warning: 'warning', error: 'error' };

  let held = $state(false);
  const passing = $derived(notices.list.find((n) => n.tone === 'info'));
  $effect(() => {
    const n = passing;
    if (!n || held) return;
    const timer = setTimeout(() => notices.dismiss(n.id), n.action ? ACTION_MS : PLAIN_MS);
    return () => clearTimeout(timer);
  });

  function close(n: Notice) {
    notices.dismiss(n.id);
    // The button that had focus or the pointer is gone, and may send no
    // leaving event, which would hold the next message forever.
    held = false;
  }
  function act(n: Notice) {
    close(n);
    n.action?.run();
  }
</script>

{#snippet message(n: Notice)}
  <div class="notice {n.tone}">
    <Icon name={icons[n.tone]!} />
    <p>{n.text}</p>
    {#if n.action}
      <Button size="sm" variant="soft" tone="accent" title={n.action.shortcut} onclick={() => act(n)}>
        {n.action.label}
      </Button>
    {/if}
    <button class="dismiss" onclick={() => close(n)} aria-label="Dismiss">
      <Icon name="x" size={14} />
    </button>
  </div>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="notices"
  style:--lift="{lift}px"
  onpointerenter={() => (held = true)}
  onpointerleave={() => (held = false)}
  onfocusin={() => (held = true)}
  onfocusout={() => (held = false)}
>
  <!-- Both regions are always present: screen readers announce what's added
       to a live region, not a region that arrives with its text. -->
  <div role="alert">
    {#each notices.list.filter((n) => n.tone !== 'info') as n (n.id)}{@render message(n)}{/each}
  </div>
  <div role="status">
    {#each notices.list.filter((n) => n.tone === 'info') as n (n.id)}{@render message(n)}{/each}
  </div>
</div>

<style>
  .notices {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
    padding: 0 var(--s-4);
    margin-bottom: calc(var(--s-5) + var(--lift));
    /* Only the messages take the pointer, not the space around them. */
    pointer-events: none;
  }
  .notices > div {
    max-width: 100%;
  }
  .notice {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    box-sizing: border-box;
    max-width: 560px;
    padding: var(--s-2) var(--s-2) var(--s-2) var(--s-4);
    border-radius: var(--r-3);
    background: var(--raised);
    box-shadow: var(--shadow-float);
    line-height: 1.45;
    pointer-events: auto;
    animation: float-in var(--dur) var(--ease);
  }
  p {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .notice > :global(svg) {
    flex: none;
    color: var(--muted);
  }
  .warning > :global(svg) {
    color: var(--amber);
  }
  .error > :global(svg) {
    color: var(--red);
  }
  .notice > :global(.btn) {
    flex: none;
  }
  .dismiss {
    display: grid;
    place-items: center;
    flex: none;
    width: var(--control-sm);
    height: var(--control-sm);
    border-radius: var(--r-1);
    color: var(--muted);
  }
  .dismiss:hover {
    background: var(--hover);
    color: var(--ink);
  }
</style>
