<script lang="ts">
  import { slide } from "svelte/transition";
  import Tx from "$lib/components/Tx.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import TimeBar from "./TimeBar.svelte";
  import { t } from "$lib/i18n";
  import { KIND_COLORS, KIND_ORDER, fmtDur, splitTotal, actLabel } from "$lib/charfmt";
  import type { Character, TimeSplit } from "$lib/api";

  let { c }: { c: Character } = $props();

  const parts = (s: TimeSplit) =>
    KIND_ORDER.map((k) => ({ key: k, label: $t(`char.kind.${k}`), secs: s[k], color: KIND_COLORS[k] }));

  const total = $derived(splitTotal(c.campaign));
  const acts = $derived(c.acts.filter((a) => splitTotal(a.time) > 0));
  const maxAct = $derived(Math.max(1, ...acts.map((a) => splitTotal(a.time))));
  let open = $state<string | null>(null);
</script>

<div class="card ornate block">
  <div class="head">
    <h2><Tx text={$t("char.campaignSummary")} /></h2>
    <span class="state">
      {c.campaignDone != null
        ? $t("char.campaignDone", { time: $fmtDur(c.campaignDone) })
        : $t("char.campaignOngoing")}
    </span>
  </div>
  <div class="hero">{$fmtDur(total)}</div>
  <TimeBar parts={parts(c.campaign)} height={22} />
  <div class="legend">
    {#each KIND_ORDER as k}
      <span class="lg">
        <span class="sw" style="background: {KIND_COLORS[k]}"></span>
        {$t(`char.kind.${k}`)}
        <b>{$fmtDur(c.campaign[k])}</b>
      </span>
    {/each}
  </div>
</div>

<div class="card ornate block">
  <div class="head">
    <h2><Tx text={$t("char.perAct")} /></h2>
  </div>
  <div class="acts">
    {#each acts as a (a.act)}
      <div class="act">
        <button class="row" onclick={() => (open = open === a.act ? null : a.act)} aria-expanded={open === a.act}>
          <span class="name">{actLabel(a.act, $t)}</span>
          <TimeBar parts={parts(a.time)} scale={maxAct} />
          <span class="sum">{$fmtDur(splitTotal(a.time))}</span>
          <span class="meta">
            {#if a.startLevel != null && a.endLevel != null}
              {$t("char.actLevels", { a: a.startLevel, b: a.endLevel })}
            {/if}
          </span>
          <span class="meta deaths" title={$t("char.deaths")}>☠ {a.deaths}</span>
          <span class="chev"><Icon name={open === a.act ? "up" : "down"} size={14} /></span>
        </button>
        {#if open === a.act}
          <div class="zones" transition:slide={{ duration: 200 }}>
            <table>
              <thead>
                <tr>
                  <th class="label">{$t("char.zone")}</th>
                  <th class="label num">{$t("char.time")}</th>
                  <th class="label num">{$t("char.visits")}</th>
                  <th class="label num">{$t("char.deaths")}</th>
                </tr>
              </thead>
              <tbody>
                {#each a.zones as z (z.id)}
                  <tr>
                    <td lang="en">{z.name}</td>
                    <td class="num">{$fmtDur(z.secs)}</td>
                    <td class="num">{z.visits}</td>
                    <td class={["num", { bad: z.deaths > 0 }]}>{z.deaths}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </div>
    {/each}
  </div>
  <div class="legend small">
    {#each KIND_ORDER as k}
      <span class="lg"><span class="sw" style="background: {KIND_COLORS[k]}"></span>{$t(`char.kind.${k}`)}</span>
    {/each}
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
    font-size: 26px;
    color: var(--text);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: 13px;
    color: var(--text-dim);
  }
  .legend.small {
    font-size: 12px;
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
    flex: none;
  }
  .acts {
    display: flex;
    flex-direction: column;
  }
  .act + .act {
    border-top: 1px solid var(--line);
  }
  .row {
    width: 100%;
    display: grid;
    grid-template-columns: 96px 1fr 96px 112px 48px 18px;
    align-items: center;
    gap: 12px;
    padding: 9px 4px;
    background: none;
    border: 0;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    border-radius: 6px;
    transition: background 150ms ease;
  }
  .row:hover {
    background: rgba(201, 166, 94, 0.05);
  }
  .name {
    font-family: var(--font-display);
    font-size: 13px;
    color: var(--gold);
  }
  .sum {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .meta {
    color: var(--text-dim);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .deaths {
    text-align: right;
  }
  .chev {
    color: var(--text-faint);
    display: grid;
    place-items: center;
  }
  .zones {
    padding: 0 4px 10px 108px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12.5px;
  }
  th {
    text-align: left;
    padding: 4px 6px;
  }
  td {
    padding: 4px 6px;
    border-top: 1px solid var(--line);
    color: var(--text-dim);
  }
  td:first-child {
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
