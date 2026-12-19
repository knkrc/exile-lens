<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { fly, fade } from "svelte/transition";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Icon from "./Icon.svelte";
  import { t } from "$lib/i18n";
  import {
    currencyShort,
    fmtAmount,
    timeAgo,
    type PriceCheckResult,
    type StatFilter,
    type ParsedItem,
  } from "$lib/api";

  let {
    item,
    result = null,
    loading = false,
    error = null,
    showFilters = false,
    compact = false,
    onsearch,
  }: {
    item: ParsedItem | null;
    result?: PriceCheckResult | null;
    loading?: boolean;
    error?: string | null;
    showFilters?: boolean;
    compact?: boolean;
    onsearch?: (filters: StatFilter[]) => void;
  } = $props();

  let filters = $state<StatFilter[]>([]);
  $effect(() => {
    filters = result ? result.filters.map((f) => ({ ...f })) : [];
  });

  const title = $derived(item?.name ?? item?.baseType ?? "");
  const rarityClass = $derived(`rarity-${item?.rarity ?? "other"}`);
  const matched = $derived(filters.filter((f) => f.id));
  const unmatched = $derived(filters.filter((f) => !f.id));

  function cur(c: string) {
    return currencyShort[c] ?? c;
  }

  const kindColor: Record<string, string> = {
    implicit: "var(--mod-implicit)",
    rune: "var(--mod-rune)",
    enchant: "var(--mod-rune)",
    desecrated: "var(--mod-desecrated)",
    fractured: "var(--mod-fractured)",
    crafted: "var(--mod-rune)",
    explicit: "var(--r-magic)",
  };
</script>

<div class={["result", { compact }]}>
  {#if item}
    <div class="head" in:fade={{ duration: 180 }}>
      <div class="titles">
        <div class="name {rarityClass}" lang="en">{title}</div>
        {#if item.name}<div class="base">{item.baseType}</div>{/if}
      </div>
      <div class="chips">
        {#if item.itemLevel}<span class="chip">{$t("price.ilvl")} {item.itemLevel}</span>{/if}
        {#if item.stackSize}<span class="chip">×{item.stackSize[0]}</span>{/if}
        {#if item.corrupted}<span class="chip bad">{$t("price.corrupted")}</span>{/if}
      </div>
    </div>
  {/if}

  {#if error}
    <div class="error" in:fly={{ y: 6, duration: 200 }}>{error}</div>
  {:else if loading && !result}
    <div class="loading">
      <div class="skeleton" style="height: 54px"></div>
      {#each Array(5) as _, i}
        <div class="skeleton" style="height: 26px; opacity: {1 - i * 0.15}"></div>
      {/each}
    </div>
  {:else if result}
    {#if result.estimate}
      <div class="estimate card ornate" in:fly={{ y: 8, duration: 320 }}>
        <div>
          <div class="label"><Tx text={$t("price.estimate")} /></div>
          <div class="big">
            {fmtAmount(result.estimate.low)}<span class="dash">–</span>{fmtAmount(result.estimate.median)}
            <span class="cur">{cur(result.estimate.currency)}</span>
          </div>
        </div>
        <div class="count">
          <span class="n">{result.total.toLocaleString()}</span>
          <span class="label"><Tx text={$t("price.listings")} /></span>
        </div>
      </div>
    {/if}

    {#if showFilters && filters.length}
      <div class="filters" in:fade={{ duration: 200 }}>
        <div class="row-head">
          <span class="label"><Tx text={$t("price.filters")} /></span>
          <button class="btn" onclick={() => onsearch?.(filters)} disabled={loading}>
            <Icon name="search" size={14} />{$t("price.search")}
          </button>
        </div>
        {#each matched as f, i (f.text + i)}
          <label class={["filter", { off: !f.enabled }]}>
            <input type="checkbox" bind:checked={f.enabled} />
            <span class="ftext" style="color: {kindColor[f.kind]}">{f.text}</span>
            {#if f.tier}<span class="tier">T{f.tier}</span>{/if}
            {#if f.value !== null}
              <input class="min" type="number" step="any" bind:value={f.min} disabled={!f.enabled} />
            {/if}
          </label>
        {/each}
        {#if unmatched.length}
          <details class="unmatched">
            <summary class="label"><Tx text={$t("price.unmatched")} /> ({unmatched.length})</summary>
            {#each unmatched as f}<div class="u">{f.text}</div>{/each}
          </details>
        {/if}
      </div>
    {/if}

    <div class={["listings", { dim: loading }]}>
      {#if result.listings.length === 0}
        <div class="empty">{$t("price.noResults")}</div>
      {/if}
      {#each result.listings as l, i (l.id)}
        <div class="listing" in:fly={{ y: 10, duration: 260, delay: Math.min(i, 12) * 28 }}>
          <span class="price">
            {#if l.price}
              <b>{fmtAmount(l.price.amount)}</b> <span class="cur">{cur(l.price.currency)}</span>
            {:else}—{/if}
          </span>
          {#if result.mode === "exchange" && l.stock}
            <span class="meta">×{l.stock}</span>
          {:else if l.itemLevel}
            <span class="meta">{l.itemLevel}</span>
          {:else}
            <span class="meta"></span>
          {/if}
          <span class="seller" title={l.seller}>
            <span class={["online", { on: l.online }]}></span>{l.seller}
          </span>
          <span class="age"><Icon name="clock" size={12} />{timeAgo(l.indexed, $t)}</span>
        </div>
      {/each}
    </div>

    <button class="trade-link" onclick={() => openUrl(result!.tradeUrl)}>
      <Icon name="external" size={14} />{$t("price.openTrade")}
      <span class="league">{result.league}</span>
    </button>
  {/if}
</div>

<style>
  .result {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 10px;
  }
  .name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 17px;
    letter-spacing: 0.03em;
    text-shadow: 0 0 18px currentColor;
    line-height: 1.2;
  }
  .compact .name {
    font-size: 15px;
  }
  .base {
    color: var(--text-dim);
    font-size: 13px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    justify-content: flex-end;
  }
  .chip {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 99px;
    border: 1px solid var(--line-strong);
    color: var(--text-dim);
    white-space: nowrap;
  }
  .chip.bad {
    color: var(--bad);
    border-color: rgba(217, 101, 75, 0.4);
  }
  .error {
    padding: 12px;
    border-radius: var(--radius-sm);
    border: 1px solid rgba(217, 101, 75, 0.4);
    background: rgba(217, 101, 75, 0.08);
    color: #f0a08e;
  }
  .loading {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .estimate {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 12px 16px;
    background: linear-gradient(135deg, rgba(201, 166, 94, 0.12), rgba(24, 21, 18, 0.9) 60%);
    border-color: rgba(201, 166, 94, 0.3);
  }
  .big {
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 700;
    color: var(--gold-bright);
  }
  .big .dash {
    color: var(--text-faint);
    margin: 0 4px;
  }
  .big .cur {
    font-size: 14px;
    color: var(--gold);
  }
  .count {
    text-align: right;
    display: flex;
    flex-direction: column;
  }
  .count .n {
    font-size: 18px;
    font-weight: 700;
  }
  .filters {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .row-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;
  }
  .row-head .btn {
    padding: 5px 12px;
  }
  .filter {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-1);
    border: 1px solid var(--line);
    transition: opacity 160ms ease;
    cursor: pointer;
  }
  .filter.off {
    opacity: 0.45;
  }
  .filter input[type="checkbox"] {
    accent-color: var(--gold);
    padding: 0;
  }
  .ftext {
    flex: 1;
    font-size: 13px;
  }
  .tier {
    font-size: 11px;
    color: var(--text-faint);
  }
  .min {
    width: 64px;
    padding: 3px 6px;
    font-size: 12px;
    text-align: right;
  }
  .unmatched .u {
    font-size: 12px;
    color: var(--text-faint);
    padding: 2px 8px;
  }
  .unmatched summary {
    cursor: pointer;
    padding: 4px 0;
  }
  .listings {
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-y: auto;
    min-height: 0;
    transition: opacity 200ms ease;
  }
  .listings.dim {
    opacity: 0.5;
  }
  .listing {
    display: grid;
    grid-template-columns: 92px 40px 1fr 64px;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    font-size: 13px;
    transition: background 140ms ease;
  }
  .listing:nth-child(odd) {
    background: rgba(255, 255, 255, 0.02);
  }
  .listing:hover {
    background: rgba(201, 166, 94, 0.07);
  }
  .price b {
    color: var(--gold-bright);
  }
  .price .cur,
  .meta {
    color: var(--text-dim);
    font-size: 12px;
  }
  .seller {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-dim);
  }
  .online {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--text-faint);
    flex-shrink: 0;
  }
  .online.on {
    background: var(--good);
  }
  .age {
    display: flex;
    align-items: center;
    gap: 4px;
    justify-content: flex-end;
    color: var(--text-faint);
    font-size: 12px;
  }
  .empty {
    padding: 20px;
    text-align: center;
    color: var(--text-faint);
  }
  .trade-link {
    display: flex;
    align-items: center;
    gap: 8px;
    border: none;
    background: transparent;
    color: var(--text-dim);
    font-size: 12px;
    padding: 4px 2px;
    transition: color 140ms ease;
  }
  .trade-link:hover {
    color: var(--gold-bright);
  }
  .league {
    margin-left: auto;
    color: var(--text-faint);
  }
</style>
