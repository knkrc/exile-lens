<script lang="ts" module>
  import type { Market } from "$lib/api";
  // Sekme değişince yeniden çekmemek için veri modül düzeyinde tutulur.
  let cached = $state<Market | null>(null);
</script>

<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { onMount } from "svelte";
  import { fade, fly } from "svelte/transition";
  import Icon from "$lib/components/Icon.svelte";
  import { t, locale } from "$lib/i18n";
  import { api, errorCode, timeAgo, type MarketItem } from "$lib/api";

  type Sort = "value" | "change" | "volume" | "name";

  let loading = $state(false);
  let error = $state<string | null>(null);
  let category = $state<string>("all");
  let query = $state("");
  let sort = $state<Sort>("value");
  let limit = $state(80);
  let opening = $state<string | null>(null);

  /** Item'ın trade sayfasını tarayıcıda açar. Pahalı itemlar divine, diğerleri exalted karşılığında aranır. */
  async function open(i: MarketItem) {
    if (opening) return;
    const key = i.category + i.id;
    opening = key;
    error = null;
    const have = data && data.divineEx > 0 && i.valueEx >= data.divineEx ? "divine" : "exalted";
    try {
      await api.openMarketItem(i.name, have);
    } catch (e) {
      error = errorCode(e);
    } finally {
      opening = null;
    }
  }

  async function load(force = false) {
    if (loading) return;
    loading = true;
    error = null;
    try {
      cached = await api.market(force);
    } catch (e) {
      error = errorCode(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    if (!cached) load();
  });

  const data = $derived(cached);
  const labels = $derived(new Map((data?.categories ?? []).map((c) => [c.key, c.label])));

  const filtered = $derived.by<MarketItem[]>(() => {
    if (!data) return [];
    const q = query.trim().toLowerCase();
    const list = data.items.filter(
      (i) => (category === "all" || i.category === category) && (!q || i.name.toLowerCase().includes(q)),
    );
    const by: Record<Sort, (a: MarketItem, b: MarketItem) => number> = {
      value: (a, b) => b.valueDiv - a.valueDiv,
      change: (a, b) => (b.change ?? -Infinity) - (a.change ?? -Infinity),
      volume: (a, b) => b.volumeDiv - a.volumeDiv,
      name: (a, b) => a.name.localeCompare(b.name),
    };
    return list.sort(by[sort]);
  });

  // Filtre değişince listeyi baştan ve kısa göster; kaydırdıkça uzar.
  $effect(() => {
    void category;
    void query;
    void sort;
    limit = 80;
  });
  const shown = $derived(filtered.slice(0, limit));

  function onScroll(e: Event) {
    const el = e.currentTarget as HTMLElement;
    if (el.scrollTop + el.clientHeight > el.scrollHeight - 400 && limit < filtered.length) limit += 80;
  }

  const nf = (max: number) =>
    new Intl.NumberFormat($locale === "tr" ? "tr-TR" : "en-US", { maximumFractionDigits: max });

  /** Ana fiyat: 1 divine'dan pahalıysa divine, değilse exalted. */
  function main(i: MarketItem): { v: string; unit: string } {
    const div = data?.divineEx ?? 0;
    if (div > 0 && i.valueEx >= div) return { v: nf(i.valueDiv >= 100 ? 0 : 2).format(i.valueDiv), unit: "div" };
    if (i.valueEx >= 1) return { v: nf(i.valueEx >= 100 ? 0 : 1).format(i.valueEx), unit: "ex" };
    return { v: nf(i.valueEx >= 0.1 ? 2 : 3).format(i.valueEx), unit: "ex" };
  }

  /** Yardımcı satır: divine karşılığı ya da 1 exalted'a kaç adet. */
  function alt(i: MarketItem): string {
    const div = data?.divineEx ?? 0;
    if (div > 0 && i.valueEx >= div) return `≈ ${nf(0).format(i.valueEx)} ex`;
    if (i.valueEx >= 1) return div > 0 ? `≈ ${nf(3).format(i.valueDiv)} div` : "";
    if (i.valueEx > 0) return $t("market.perEx", { n: nf(i.valueEx > 0.01 ? 1 : 0).format(1 / i.valueEx) });
    return "";
  }

  function spark(points: number[]): string {
    if (points.length < 2) return "";
    const min = Math.min(...points);
    const max = Math.max(...points);
    const span = max - min || 1;
    return points
      .map((p, idx) => `${((idx / (points.length - 1)) * 56 + 2).toFixed(1)},${(16 - ((p - min) / span) * 14).toFixed(1)}`)
      .join(" ");
  }

  function errorText(code: string): string {
    if (code.startsWith("rate-limited:")) return $t("price.rateLimited", { s: code.split(":")[1] });
    return code === "network" ? $t("err.network") : `${$t("market.error")} (${code})`;
  }
</script>

<div class="market">
  <div class="toolbar">
    <div class="search">
      <Icon name="search" size={14} />
      <input bind:value={query} placeholder={$t("market.search")} spellcheck="false" />
    </div>
    <select bind:value={sort} aria-label={$t("market.sort")}>
      <option value="value">{$t("market.sort.value")}</option>
      <option value="change">{$t("market.sort.change")}</option>
      <option value="volume">{$t("market.sort.volume")}</option>
      <option value="name">{$t("market.sort.name")}</option>
    </select>
    <button class="btn ghost" onclick={() => load(true)} disabled={loading} title={$t("market.refresh")}>
      <span class={["spin", { on: loading }]}><Icon name="refresh" size={15} /></span>
    </button>
  </div>

  {#if data}
    <nav class="cats" in:fade={{ duration: 200 }}>
      <button class={["cat", { active: category === "all" }]} onclick={() => (category = "all")}>
        {$t("market.all")} <span class="count">{data.items.length}</span>
      </button>
      {#each data.categories as c (c.key)}
        <button class={["cat", { active: category === c.key }]} onclick={() => (category = c.key)} lang="en">
          {c.label} <span class="count">{c.count}</span>
        </button>
      {/each}
    </nav>
  {/if}

  {#if error}
    <div class="err card" in:fly={{ y: 6, duration: 250 }}>
      <span>{errorText(error)}</span>
      <button class="btn ghost" onclick={() => load(true)}>{$t("common.retry")}</button>
    </div>
  {/if}

  <div class="card list" onscroll={onScroll}>
    {#if !data && loading}
      {#each Array(10) as _, i (i)}
        <div class="row-sk skeleton"></div>
      {/each}
    {:else if data}
      <div class="head">
        <span></span>
        <span><Tx text={$t("market.item")} /></span>
        <span class="r"><Tx text={$t("market.price")} /></span>
        <span class="r"><Tx text={$t("market.change")} /></span>
        <span class="r vol"><Tx text={$t("market.volume")} /></span>
        <span></span>
      </div>
      {#each shown as i (i.category + i.id)}
        <button
          class={["row", { busy: opening === i.category + i.id }]}
          onclick={() => open(i)}
          title={$t("market.open")}
        >
          <span class="ico">{#if i.image}<img src={i.image} alt="" loading="lazy" />{/if}</span>
          <span class="nm">
            <span class="name" lang="en">{i.name}</span>
            {#if category === "all"}<span class="catlbl" lang="en">{labels.get(i.category)}</span>{/if}
          </span>
          <span class="r price">
            <span class="pv">{main(i).v} <small>{main(i).unit}</small></span>
            <span class="alt">{alt(i)}</span>
          </span>
          <span class="r chg">
            {#if i.sparkline.length > 1}
              <svg width="60" height="18" viewBox="0 0 60 18" aria-hidden="true">
                <polyline points={spark(i.sparkline)} class={(i.change ?? 0) >= 0 ? "up" : "down"} />
              </svg>
            {/if}
            {#if i.change !== null}
              <span class={(i.change ?? 0) >= 0 ? "good" : "bad"}>
                {i.change > 0 ? "+" : ""}{nf(i.change > -10 && i.change < 10 ? 1 : 0).format(i.change)}%
              </span>
            {:else}
              <span class="faint">—</span>
            {/if}
          </span>
          <span class="r vol faint">{i.volumeDiv > 0 ? `${nf(i.volumeDiv >= 10 ? 0 : 1).format(i.volumeDiv)} div` : "—"}</span>
          <span class="go"><Icon name="external" size={13} /></span>
        </button>
      {:else}
        <p class="none">{$t("market.none")}</p>
      {/each}
    {/if}
  </div>

  {#if data}
    <p class="src faint">
      {$t("market.source", {
        league: data.league,
        div: nf(0).format(data.divineEx),
        ago: timeAgo(new Date(data.fetchedAt * 1000).toISOString(), $t),
      })}
    </p>
  {/if}
</div>

<style>
  .market {
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex: 1;
    min-height: 0;
  }
  .toolbar {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--bg-1);
    color: var(--text-faint);
  }
  .search input {
    flex: 1;
    border: none;
    background: transparent;
    padding: 9px 0;
    outline: none;
  }
  .search:focus-within {
    border-color: var(--gold-dim);
  }
  select {
    width: auto;
  }
  .spin {
    display: inline-flex;
  }
  .spin.on {
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .cats {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .cat {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: 1px solid var(--line);
    background: var(--bg-1);
    color: var(--text-dim);
    padding: 4px 10px;
    border-radius: 99px;
    font-size: 12px;
    transition:
      color 200ms ease,
      border-color 200ms ease,
      background 200ms ease;
  }
  .cat:hover {
    color: var(--text);
  }
  .cat.active {
    color: var(--gold-bright);
    border-color: rgba(201, 166, 94, 0.5);
    background: rgba(201, 166, 94, 0.12);
  }
  .count {
    font-size: 10px;
    padding: 0 6px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-faint);
  }

  .err {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 14px;
    color: var(--bad);
    border-color: rgba(217, 101, 75, 0.4);
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 10px 10px;
  }
  .head,
  .row {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) 150px 120px 90px 16px;
    align-items: center;
    gap: 12px;
  }
  .head {
    position: sticky;
    top: -6px;
    z-index: 1;
    padding: 10px 8px 8px;
    background: var(--panel-solid);
    border-bottom: 1px solid var(--line);
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-faint);
  }
  .row {
    width: 100%;
    padding: 6px 8px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    animation: rowIn 260ms var(--ease-out) both;
    transition: background 150ms ease;
  }
  @keyframes rowIn {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .row:hover {
    background: rgba(255, 255, 255, 0.035);
    border-color: var(--line);
  }
  .row:active {
    transform: scale(0.995);
  }
  .row.busy {
    animation: pulse 1s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      background: rgba(201, 166, 94, 0.1);
    }
  }
  .go {
    color: var(--text-faint);
    opacity: 0;
    transition: opacity 150ms ease;
  }
  .row:hover .go,
  .row.busy .go {
    opacity: 1;
    color: var(--gold);
  }
  .r {
    text-align: right;
    justify-self: end;
  }
  .ico {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
  }
  .ico img {
    max-width: 32px;
    max-height: 32px;
    object-fit: contain;
    filter: drop-shadow(0 2px 3px rgba(0, 0, 0, 0.6));
  }
  .nm {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    font-weight: 600;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .catlbl {
    font-size: 11px;
    color: var(--text-faint);
  }
  .price {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }
  .pv {
    font-weight: 700;
    color: var(--gold-bright);
    font-variant-numeric: tabular-nums;
  }
  .pv small {
    font-weight: 500;
    color: var(--gold);
  }
  .alt {
    font-size: 11px;
    color: var(--text-faint);
  }
  .chg {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  polyline {
    fill: none;
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  polyline.up {
    stroke: var(--good);
  }
  polyline.down {
    stroke: var(--bad);
  }
  .good {
    color: var(--good);
  }
  .bad {
    color: var(--bad);
  }
  .faint {
    color: var(--text-faint);
  }
  .vol {
    font-size: 12px;
  }
  .row-sk {
    height: 40px;
    border-radius: 8px;
    margin: 4px 0;
  }
  .none {
    color: var(--text-faint);
    font-size: 13px;
    padding: 12px 8px;
  }
  .src {
    margin: 0;
    font-size: 12px;
  }

  @media (max-width: 900px) {
    .head,
    .row {
      grid-template-columns: 36px minmax(0, 1fr) 130px 110px 16px;
    }
    .vol {
      display: none;
    }
  }
</style>
