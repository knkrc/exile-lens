<script lang="ts">
  // Level başına ortalama XP/saat, karakterin oyun süresine göre.
  // Tek seri: lejant yok; üzerine gelince dikey çizgi ve ipucu.
  import { t } from "$lib/i18n";
  import { fmtDur, fmtWhen } from "$lib/charfmt";
  import { fmtXp } from "$lib/xp";

  export type Point = { level: number; play: number; at: number; rate: number; took: number };
  let { points }: { points: Point[] } = $props();

  let w = $state(600);
  const H = 230;
  const M = { l: 54, r: 14, t: 14, b: 28 };

  const xMax = $derived(Math.max(1, ...points.map((p) => p.play)));
  const yMax = $derived(niceMax(Math.max(1, ...points.map((p) => p.rate))));
  const iw = $derived(Math.max(10, w - M.l - M.r));
  const ih = H - M.t - M.b;
  const x = (v: number) => M.l + (v / xMax) * iw;
  const y = (v: number) => M.t + ih - (v / yMax) * ih;

  function niceMax(v: number) {
    const p = 10 ** Math.floor(Math.log10(v));
    for (const m of [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10]) if (v <= m * p) return m * p;
    return 10 * p;
  }

  const line = $derived(points.map((p, i) => `${i ? "L" : "M"}${x(p.play).toFixed(1)},${y(p.rate).toFixed(1)}`).join(""));
  const area = $derived(
    points.length ? `${line}L${x(points.at(-1)!.play).toFixed(1)},${y(0)}L${x(points[0].play).toFixed(1)},${y(0)}Z` : "",
  );
  const yTicks = $derived([0, yMax / 2, yMax]);
  const xTicks = $derived.by(() => {
    const hours = xMax / 3600;
    const step = hours <= 2 ? 0.5 : hours <= 6 ? 1 : hours <= 15 ? 2 : hours <= 40 ? 5 : hours <= 100 ? 10 : 25;
    const out: number[] = [];
    for (let h = 0; h <= hours + 1e-9; h += step) out.push(h * 3600);
    return out;
  });
  // Ortalama: toplam XP / toplam süre (erken level'lar ağırlık kazanmasın)
  const avg = $derived.by(() => {
    const secs = points.reduce((a, p) => a + p.took, 0);
    return secs ? points.reduce((a, p) => a + (p.rate * p.took) / 3600, 0) / (secs / 3600) : 0;
  });

  let hover = $state<Point | null>(null);
  function move(e: PointerEvent) {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * w;
    let best: Point | null = null;
    let d = Infinity;
    for (const p of points) {
      const dd = Math.abs(x(p.play) - px);
      if (dd < d) [d, best] = [dd, p];
    }
    hover = best;
  }
</script>

<div class="chart" bind:clientWidth={w}>
  <svg width={w} height={H} onpointermove={move} onpointerleave={() => (hover = null)} role="img">
    <defs>
      <linearGradient id="xpfill" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#c4952c" stop-opacity="0.28" />
        <stop offset="1" stop-color="#c4952c" stop-opacity="0" />
      </linearGradient>
    </defs>
    {#each yTicks as v}
      <line class="grid" x1={M.l} x2={w - M.r} y1={y(v)} y2={y(v)} />
      <text class="ax" x={M.l - 8} y={y(v) + 4} text-anchor="end">{fmtXp(v)}/h</text>
    {/each}
    {#each xTicks as v}
      <text class="ax" x={x(v)} y={H - 8} text-anchor="middle">{Math.round((v / 3600) * 10) / 10}h</text>
    {/each}
    {#if avg > 0}
      <line class="avg" x1={M.l} x2={w - M.r} y1={y(avg)} y2={y(avg)} />
      <text class="ax avgt" x={w - M.r} y={y(avg) - 5} text-anchor="end">⌀ {fmtXp(avg)}/h</text>
    {/if}
    <path d={area} fill="url(#xpfill)" />
    <path class="ln" d={line} />
    {#if hover}
      <line class="cross" x1={x(hover.play)} x2={x(hover.play)} y1={M.t} y2={M.t + ih} />
      <circle class="dot" cx={x(hover.play)} cy={y(hover.rate)} r="4.5" />
    {/if}
  </svg>
  {#if hover}
    <div class="tip" style="left: {Math.min(x(hover.play), w - 170)}px">
      <b>{$t("char.level")} {hover.level}</b>
      <span>{fmtXp(hover.rate)}/h</span>
      <span class="dim">{$fmtDur(hover.took)} · {$fmtWhen(hover.at)}</span>
    </div>
  {/if}
</div>

<style>
  .chart {
    position: relative;
    width: 100%;
  }
  svg {
    display: block;
    overflow: visible;
  }
  .grid {
    stroke: var(--line);
    stroke-dasharray: 3 4;
  }
  .ax {
    fill: var(--text-faint);
    font-size: 11px;
  }
  .avg {
    stroke: var(--text-faint);
    stroke-dasharray: 2 3;
  }
  .avgt {
    fill: var(--text-dim);
  }
  .ln {
    fill: none;
    stroke: #c4952c;
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .cross {
    stroke: var(--line-strong);
  }
  .dot {
    fill: #c4952c;
    stroke: var(--panel-solid);
    stroke-width: 2;
  }
  .tip {
    position: absolute;
    top: 0;
    transform: translateX(10px);
    pointer-events: none;
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 6px 10px;
    border-radius: 6px;
    background: var(--bg-3);
    border: 1px solid var(--line-strong);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .dim {
    color: var(--text-dim);
    font-size: 11.5px;
  }
</style>
