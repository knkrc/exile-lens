<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { fly, scale } from "svelte/transition";
  import Icon from "$lib/components/Icon.svelte";
  import { t, type Key } from "$lib/i18n";

  let { icon, title, desc }: { icon: any; title: Key; desc: Key } = $props();
</script>

<section class="soon">
  <div class="emblem" in:scale={{ start: 0.85, duration: 500 }}>
    <span class="ring r1"></span>
    <span class="ring r2"></span>
    <Icon name={icon} size={38} />
  </div>
  <h1 in:fly={{ y: 10, duration: 400, delay: 80 }}><Tx text={$t(title)} /></h1>
  <p in:fly={{ y: 10, duration: 400, delay: 140 }}>{$t(desc)}</p>
  <span class="badge" in:fly={{ y: 10, duration: 400, delay: 200 }}>{$t("common.soon")}</span>
</section>

<style>
  .soon {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
  }
  .emblem {
    position: relative;
    width: 120px;
    height: 120px;
    display: grid;
    place-items: center;
    color: var(--gold-bright);
    margin-bottom: 8px;
  }
  .ring {
    position: absolute;
    inset: 0;
    border: 1px solid var(--gold-dim);
    transform: rotate(45deg);
  }
  .r1 {
    animation: spin 18s linear infinite;
  }
  .r2 {
    inset: 14px;
    border-color: rgba(201, 166, 94, 0.4);
    animation: spin 12s linear infinite reverse;
  }
  @keyframes spin {
    to {
      transform: rotate(405deg);
    }
  }
  h1 {
    font-size: 26px;
    color: var(--gold-bright);
  }
  p {
    max-width: 420px;
    color: var(--text-dim);
    margin: 0;
  }
  .badge {
    margin-top: 6px;
    font-family: var(--font-display);
    font-size: 12px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--gold);
    padding: 4px 14px;
    border: 1px solid var(--gold-dim);
    border-radius: 99px;
  }
</style>
