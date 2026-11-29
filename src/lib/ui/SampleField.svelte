<script lang="ts">
  import Icon from './Icon.svelte';

  // The sample text every preview shows. Drawn as a bordered field, with hover
  // and focus states, so it reads as somewhere to type rather than a heading.
  interface Props {
    value: string;
    placeholder?: string;
  }
  let {
    value = $bindable(),
    placeholder = "Type to preview. Empty shows each family's name.",
  }: Props = $props();
  let input = $state<HTMLInputElement>();
</script>

<label class="sample-field">
  <span class="visually-hidden">Sample text</span>
  <input type="text" bind:this={input} bind:value {placeholder} spellcheck="false" />
  {#if value}
    <button type="button" class="clear" onclick={() => { value = ''; input?.focus(); }} aria-label="Clear sample text">
      <Icon name="x" size={12} />
    </button>
  {/if}
</label>

<style>
  .sample-field {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex: 1 1 240px;
    min-width: 0;
    height: var(--control);
    padding: 0 var(--s-2) 0 var(--s-3);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--sheet);
    color: var(--muted);
    cursor: text;
    transition: border-color var(--dur-fast) var(--ease);
  }
  .sample-field:hover {
    border-color: var(--muted);
  }
  .sample-field:focus-within {
    border-color: var(--focus);
    box-shadow: 0 0 0 1px var(--focus);
  }
  input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    outline: none;
    color: var(--ink);
    font-size: var(--text-3);
    padding: var(--s-1) 0;
  }
  input::placeholder {
    color: var(--muted);
  }
  .clear {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    flex: none;
    border-radius: var(--r-full);
    color: var(--muted);
  }
  .clear:hover {
    background: var(--hover);
    color: var(--ink);
  }
</style>
