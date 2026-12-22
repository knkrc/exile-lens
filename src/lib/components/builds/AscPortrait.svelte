<script lang="ts">
  import { fade } from "svelte/transition";
  import { artUrl } from "$lib/api";
  import { portrait } from "$lib/buildArt";

  let { name, size = 56 }: { name: string; size?: number } = $props();
</script>

<span class="p" style="--s: {size}px" aria-hidden="true">
  <span class="mono">{name.slice(0, 1)}</span>
  {#await portrait(name) then file}
    {#if file}<img src={artUrl(file)} alt="" draggable="false" in:fade={{ duration: 260 }} />{/if}
  {/await}
</span>

<style>
  .p {
    position: relative;
    flex: none;
    width: var(--s);
    height: var(--s);
    border-radius: 50%;
    overflow: hidden;
    display: grid;
    place-items: center;
    background: radial-gradient(circle, #1f1915, #0a0908);
    box-shadow:
      0 0 0 2px var(--gold-dim),
      0 0 18px rgba(201, 166, 94, 0.16);
  }
  .mono {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 0.4);
    color: var(--gold-dim);
  }
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
