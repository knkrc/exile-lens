<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import TimeBar from "./TimeBar.svelte";
  import { t } from "$lib/i18n";
  import { KIND_COLORS, fmtDur, fmtWhen, localNow } from "$lib/charfmt";
  import type { Character } from "$lib/api";

  let { c }: { c: Character } = $props();

  // Endgame dağılımı; renkler campaign'deki sırayla aynı komşuluklarda
  const kinds = $derived([
    { key: "maps", label: $t("char.kind.maps"), secs: c.endgame.maps, color: KIND_COLORS.world },
    { key: "town", label: $t("char.kind.town"), secs: c.endgame.town, color: KIND_COLORS.town },
    { key: "other", label: $t("char.kind.other"), secs: c.endgame.other, color: KIND_COLORS.trial },
    { key: "hideout", label: $t("char.kind.hideout"), secs: c.endgame.hideout, color: KIND_COLORS.hideout },
  ]);
  const total = $derived(kinds.reduce((a, k) => a + k.secs, 0));
  const avg = $derived(c.maps.length ? c.maps.reduce((a, m) => a + m.secs, 0) / c.maps.length : 0);

  function ago(at: number) {
    const s = localNow() - at;
    return s < 90 ? $t("char.now") : $t("char.ago", { n: $fmtDur(s).split(" ").slice(0, 2).join(" ") });
  }
</script>

{#if c.maps.length === 0 && total === 0}
  <div class="card ornate block">
    <h2><Tx text={$t("char.mapHistory")} /></h2>
    <p class="empty">{$t("char.mapNone")}</p>
  </div>
{:else}
  <div class="stats">
    <div class="card stat">
      <span class="label">{$t("char.maps")}</span>
      <b>{c.endgame.mapCount}</b>
    </div>
    <div class="card stat">
      <span class="label">{$t("char.avgMap")}</span>
      <b>{$fmtDur(avg)}</b>
    </div>
    <div class="card stat">
      <span class="label">{$t("char.mapDeaths")}</span>
      <b>{c.endgame.mapDeaths}</b>
    </div>
  </div>

  <div class="card ornate block">
    <div class="head">
      <h2><Tx text={$t("char.endgame")} /></h2>
      <span class="state">{$fmtDur(total)}</span>
    </div>
    <TimeBar parts={kinds} height={18} />
    <div class="legend">
      {#each kinds as k (k.key)}
        <span class="lg"><span class="sw" style="background: {k.color}"></span>{k.label} <b>{$fmtDur(k.secs)}</b></span>
      {/each}
    </div>
  </div>

  <div class="card ornate block">
    <div class="head">
      <h2><Tx text={$t("char.mapHistory")} /></h2>
    </div>
    {#if c.maps.length}
      <div class="scroll">
        <table>
          <thead>
            <tr>
              <th class="label">Map</th>
              <th class="label num">{$t("char.mapLevel")}</th>
              <th class="label num">{$t("char.time")}</th>
              <th class="label num">{$t("char.deaths")}</th>
              <th class="label num">{$t("char.levelsGained")}</th>
              <th class="label num">{$t("char.started")}</th>
            </tr>
          </thead>
          <tbody>
            {#each c.maps as m (m.id + m.started)}
              <tr>
                <td lang="en" class="mn">{m.name}</td>
                <td class="num">{m.level}</td>
                <td class="num">{$fmtDur(m.secs)}</td>
                <td class={["num", { bad: m.deaths > 0 }]}>{m.deaths}</td>
                <td class="num">{m.levelsGained ? `+${m.levelsGained}` : "—"}</td>
                <td class="num" title={$fmtWhen(m.started)}>{ago(m.started)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="empty">{$t("char.mapNone")}</p>
    {/if}
  </div>
{/if}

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
  .empty {
    margin: 0;
    color: var(--text-dim);
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
  }
  .stat {
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .stat b {
    font-family: var(--font-display);
    font-size: 22px;
    color: var(--text);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: 13px;
    color: var(--text-dim);
  }
  .lg {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .lg b {
    color: var(--text);
    font-weight: 600;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }
  .scroll {
    max-height: 420px;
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
  .mn {
    color: var(--text);
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .bad {
    color: var(--bad);
  }
</style>
