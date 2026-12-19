<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import XpChart, { type Point } from "./XpChart.svelte";
  import { t } from "$lib/i18n";
  import { fmtDur, fmtWhen } from "$lib/charfmt";
  import { xpAt, fmtXp } from "$lib/xp";
  import type { Character } from "$lib/api";

  let { c, zoneName }: { c: Character; zoneName: (id: string | null) => string } = $props();

  /** Ardışık level atlamalarından level başına XP/saat. */
  const points = $derived.by(() => {
    const out: Point[] = [];
    const L = c.levels;
    for (let i = 0; i < L.length; i++) {
      const prev = i > 0 ? L[i - 1] : null;
      // İlk kayıt level 2 ise başlangıç (level 1, 0 sn) bilinir
      const from = prev ?? (L[i].level === 2 ? { level: 1, play: 0 } : null);
      if (!from || L[i].level <= from.level) continue;
      const took = L[i].play - from.play;
      if (took < 20) continue;
      const xp = xpAt(L[i].level) - xpAt(from.level);
      out.push({ level: L[i].level, play: L[i].play, at: L[i].at, rate: (xp / took) * 3600, took });
    }
    return out;
  });

  /** Son birkaç level'ın ortalaması: anlık XP/saat tahmini. */
  const rate = $derived.by(() => {
    const L = c.levels;
    if (L.length < 2) return 0;
    const a = L[Math.max(0, L.length - 4)];
    const b = L[L.length - 1];
    const took = b.play - a.play;
    return took > 60 ? ((xpAt(b.level) - xpAt(a.level)) / took) * 3600 : 0;
  });

  const last = $derived(c.levels.at(-1));
  const lo = $derived(xpAt(c.level));
  const hi = $derived(c.level < 100 ? xpAt(c.level + 1) : lo);
  const span = $derived(hi - lo);
  const gained = $derived(
    rate > 0 && last && span > 0 ? Math.min(span * 0.99, (rate * Math.max(0, c.play - last.play)) / 3600) : 0,
  );
  const eta = $derived(rate > 0 && span > 0 ? ((span - gained) / rate) * 3600 : null);

  const history = $derived(
    c.levels
      .map((l, i) => ({ ...l, took: i > 0 ? l.play - c.levels[i - 1].play : l.level === 2 ? l.play : null }))
      .reverse(),
  );
</script>

<div class="card ornate block">
  <div class="head">
    <h2><Tx text={$t("char.levelProgress")} /></h2>
  </div>
  {#if c.level < 100}
    <div class="hero">
      {#if rate > 0}
        {$t("char.xpRate", { rate: fmtXp(rate) })}
        {#if eta != null}<span class="eta">· {$t("char.nextLevel", { time: $fmtDur(eta) })}</span>{/if}
      {:else}
        {$t("char.level")} {c.level}
      {/if}
    </div>
    <div class="prog">
      <div class="fill" style="width: {span ? (gained / span) * 100 : 0}%">
        {#if gained / span > 0.12}<span>~{fmtXp(gained)}</span>{/if}
      </div>
      <span class="rest">{fmtXp(span - gained)}</span>
    </div>
    <div class="ends">
      <span>{fmtXp(lo)} · {$t("char.level")} {c.level}</span>
      <span>{fmtXp(hi)} · {$t("char.level")} {c.level + 1}</span>
    </div>
  {:else}
    <div class="hero">{$t("char.level")} 100</div>
  {/if}
  <p class="note">{$t("char.estimate")}</p>
</div>

{#if points.length > 1}
  <div class="card ornate block">
    <div class="head">
      <h2><Tx text={$t("char.xpGain")} /></h2>
      <span class="state">{$t("char.xpGainDesc")}</span>
    </div>
    <XpChart {points} />
  </div>
{/if}

<div class="card ornate block">
  <div class="head">
    <h2><Tx text={$t("char.levelTable")} /></h2>
  </div>
  <div class="scroll">
    <table>
      <thead>
        <tr>
          <th class="label">{$t("char.level")}</th>
          <th class="label">{$t("char.reached")}</th>
          <th class="label num">{$t("char.took")}</th>
          <th class="label">{$t("char.where")}</th>
        </tr>
      </thead>
      <tbody>
        {#each history as l (l.level + ":" + l.at)}
          <tr>
            <td class="lv">{l.level}</td>
            <td>{$fmtWhen(l.at)}</td>
            <td class="num">{l.took != null ? $fmtDur(l.took) : "—"}</td>
            <td lang="en">{zoneName(l.area)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .block {
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
  h2 {
    font-size: 15px;
    color: var(--gold-bright);
  }
  .state {
    color: var(--text-dim);
    font-size: 12.5px;
  }
  .hero {
    font-family: var(--font-display);
    font-size: 24px;
  }
  .eta {
    font-size: 17px;
    color: var(--text-dim);
  }
  .prog {
    position: relative;
    display: flex;
    gap: 2px;
    height: 26px;
    border-radius: 5px;
    background: var(--bg-3);
    overflow: hidden;
  }
  .fill {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding-right: 8px;
    background: linear-gradient(90deg, #8a6a24, #c4952c);
    color: #1a1308;
    font-size: 12.5px;
    font-weight: 700;
    transition: width 600ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .rest {
    align-self: center;
    padding-left: 8px;
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .ends {
    display: flex;
    justify-content: space-between;
    color: var(--text-faint);
    font-size: 12px;
  }
  .note {
    margin: 0;
    color: var(--text-faint);
    font-size: 12px;
  }
  .scroll {
    max-height: 340px;
    overflow-y: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--panel-solid);
    text-align: left;
    padding: 5px 8px;
  }
  td {
    padding: 5px 8px;
    border-top: 1px solid var(--line);
    color: var(--text-dim);
  }
  .lv {
    color: var(--gold-bright);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
