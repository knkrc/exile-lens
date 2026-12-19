<script lang="ts">
  // Yatay, parçalı süre çubuğu. Parçalar arasında 2px yüzey boşluğu,
  // uçlar yuvarlak; üzerine gelince parçanın adı, süresi ve yüzdesi görünür.
  import { fmtDur } from "$lib/charfmt";

  type Part = { key: string; label: string; secs: number; color: string };
  let {
    parts,
    scale = 0,
    height = 14,
  }: { parts: Part[]; scale?: number; height?: number } = $props();

  const total = $derived(parts.reduce((a, p) => a + p.secs, 0));
  // scale > 0 ise çubuk o toplamın oranı kadar uzar (act'leri karşılaştırmak için)
  const width = $derived(scale > 0 ? Math.max(0.5, (total / scale) * 100) : 100);
  const shown = $derived(parts.filter((p) => p.secs > 0));

  let tip = $state<{ x: number; y: number; p: Part } | null>(null);
</script>

<div class="track" style="height: {height}px">
  <div class="bar" style="width: {width}%">
    {#each shown as p (p.key)}
      <span
        class="seg"
        style="flex: {p.secs} 0 0; background: {p.color}"
        role="presentation"
        onpointermove={(e) => (tip = { x: e.clientX, y: e.clientY, p })}
        onpointerleave={() => (tip = null)}
      ></span>
    {/each}
  </div>
</div>

{#if tip}
  <div class="tip" style="left: {tip.x}px; top: {tip.y}px">
    <span class="sw" style="background: {tip.p.color}"></span>
    <span class="tl">{tip.p.label}</span>
    <b>{$fmtDur(tip.p.secs)}</b>
    <span class="pct">{total ? Math.round((tip.p.secs / total) * 100) : 0}%</span>
  </div>
{/if}

<style>
  .track {
    width: 100%;
    display: flex;
  }
  .bar {
    display: flex;
    gap: 2px;
    height: 100%;
    transition: width 500ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .seg {
    min-width: 3px;
    height: 100%;
    border-radius: 2px;
    transition: filter 150ms ease;
  }
  .seg:first-child {
    border-radius: 4px 2px 2px 4px;
  }
  .seg:last-child {
    border-radius: 2px 4px 4px 2px;
  }
  .seg:only-child {
    border-radius: 4px;
  }
  .seg:hover {
    filter: brightness(1.2);
  }
  .tip {
    position: fixed;
    z-index: 50;
    transform: translate(12px, -120%);
    pointer-events: none;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 10px;
    border-radius: 6px;
    background: var(--bg-3);
    border: 1px solid var(--line-strong);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.5);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .sw {
    width: 9px;
    height: 9px;
    border-radius: 2px;
  }
  .tl {
    color: var(--text-dim);
  }
  .pct {
    color: var(--text-faint);
  }
</style>
