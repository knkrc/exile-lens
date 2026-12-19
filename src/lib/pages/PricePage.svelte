<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { fly } from "svelte/transition";
  import { flip } from "svelte/animate";
  import Icon from "$lib/components/Icon.svelte";
  import PriceResult from "$lib/components/PriceResult.svelte";
  import MarketView from "$lib/components/MarketView.svelte";
  import { t, type Key } from "$lib/i18n";
  import { settings } from "$lib/stores";
  import { api, errorCode, type ParsedItem, type PriceCheckResult, type StatFilter } from "$lib/api";

  let text = $state("");
  let item = $state<ParsedItem | null>(null);
  let result = $state<PriceCheckResult | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let recent = $state<{ key: string; text: string; item: ParsedItem }[]>([]);
  let view = $state<"check" | "market">("check");

  function msg(e: unknown) {
    const code = errorCode(e);
    const key = `err.${code}` as Key;
    return $t(key) !== key ? $t(key) : code;
  }

  async function check(raw: string, filters: StatFilter[] | null = null) {
    error = null;
    loading = true;
    try {
      item = await api.parseItem(raw);
      if (!filters) result = null;
      result = await api.priceCheck(raw, { filters });
      const key = (item.name ?? "") + item.baseType;
      recent = [{ key: key + Date.now(), text: raw, item }, ...recent.filter((r) => r.text !== raw)].slice(0, 8);
    } catch (e) {
      error = msg(e);
    } finally {
      loading = false;
    }
  }
</script>

<section class="page">
  <header in:fly={{ y: -8, duration: 300 }}>
    <div class="titlebar">
      <h1><Tx text={$t("price.title")} /></h1>
      <div class="seg" role="tablist">
        <span class={["pill", view]} aria-hidden="true"></span>
        <button role="tab" aria-selected={view === "check"} class={{ on: view === "check" }} onclick={() => (view = "check")}>
          <Icon name="search" size={14} />{$t("price.tab.check")}
        </button>
        <button role="tab" aria-selected={view === "market"} class={{ on: view === "market" }} onclick={() => (view = "market")}>
          <Icon name="coins" size={14} />{$t("price.tab.market")}
        </button>
      </div>
    </div>
    <p class="sub">{$t("price.subtitle")}</p>
    <div class="keys">
      <div class="key"><kbd>{$settings?.hotkeyPriceQuick ?? "F2"}</kbd><span>{$t("price.howQuick")}</span></div>
      <div class="key"><kbd>{$settings?.hotkeyPriceDetailed ?? "Shift+F2"}</kbd><span>{$t("price.howDetailed")}</span></div>
    </div>
  </header>

  {#if view === "market"}
    <div class="view" in:fly={{ y: 10, duration: 280 }}>
      <MarketView />
    </div>
  {:else}
  <div class="grid" in:fly={{ y: 10, duration: 280 }}>
    <div class="left">
      <div class="card ornate paste">
        <div class="label"><Tx text={$t("price.paste")} /></div>
        <textarea bind:value={text} placeholder={$t("price.pastePlaceholder")} spellcheck="false"></textarea>
        <div class="actions">
          <button class="btn ghost" onclick={() => (text = "")} disabled={!text}>{$t("common.clear")}</button>
          <button class="btn" onclick={() => check(text)} disabled={!text.trim() || loading}>
            <Icon name="search" size={15} />{$t("price.check")}
          </button>
        </div>
      </div>

      <div class="card recent">
        <div class="label"><Tx text={$t("price.recent")} /></div>
        {#if recent.length === 0}
          <div class="none">{$t("price.noRecent")}</div>
        {/if}
        {#each recent as r (r.key)}
          <button class="recent-item" animate:flip={{ duration: 300 }} onclick={() => { text = r.text; check(r.text); }}>
            <span class="rarity-{r.item.rarity ?? 'other'}">{r.item.name ?? r.item.baseType}</span>
            {#if r.item.name}<span class="rb">{r.item.baseType}</span>{/if}
          </button>
        {/each}
      </div>
    </div>

    <div class="card right">
      {#if item || error || loading}
        <PriceResult {item} {result} {loading} {error} showFilters onsearch={(f) => check(text, f)} />
      {:else}
        <div class="placeholder">
          <div class="orb"><Icon name="coins" size={34} /></div>
        </div>
      {/if}
    </div>
  </div>
  {/if}
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 18px;
    height: 100%;
    min-height: 0;
  }
  h1 {
    font-size: 26px;
    color: var(--gold-bright);
  }
  .titlebar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
  }
  .seg {
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    padding: 3px;
    border: 1px solid var(--line);
    border-radius: 99px;
    background: var(--bg-1);
  }
  .seg button {
    position: relative;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 6px 14px;
    border: none;
    background: transparent;
    color: var(--text-dim);
    font-size: 13px;
    white-space: nowrap;
    transition: color 220ms ease;
  }
  .seg button.on {
    color: var(--gold-bright);
  }
  .pill {
    position: absolute;
    top: 3px;
    bottom: 3px;
    left: 3px;
    width: calc(50% - 3px);
    border-radius: 99px;
    background: rgba(201, 166, 94, 0.14);
    border: 1px solid rgba(201, 166, 94, 0.45);
    transition: transform 320ms var(--ease-spring);
  }
  .pill.market {
    transform: translateX(100%);
  }
  .view {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }
  .sub {
    margin: 4px 0 12px;
    color: var(--text-dim);
  }
  .keys {
    display: flex;
    gap: 22px;
  }
  .key {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text-dim);
    font-size: 13px;
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(260px, 340px) 1fr;
    gap: 16px;
    flex: 1;
    min-height: 0;
  }
  .left {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 0;
  }
  .paste {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  textarea {
    min-height: 150px;
    resize: vertical;
    font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
    font-size: 12px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .recent {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow-y: auto;
    min-height: 0;
    flex: 1;
  }
  .none {
    color: var(--text-faint);
    font-size: 13px;
    padding: 6px 0;
  }
  .recent-item {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 7px 10px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    text-align: left;
    transition:
      background 140ms ease,
      border-color 140ms ease;
  }
  .recent-item:hover {
    background: var(--bg-2);
    border-color: var(--line);
  }
  .rb {
    font-size: 12px;
    color: var(--text-faint);
  }
  .right {
    padding: 16px;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .right > :global(.result) {
    flex: 1;
  }
  .placeholder {
    flex: 1;
    display: grid;
    place-items: center;
  }
  .orb {
    width: 92px;
    height: 92px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--gold);
    border: 1px solid var(--gold-dim);
    background: radial-gradient(circle at 50% 40%, rgba(201, 166, 94, 0.18), transparent 70%);
    animation: pulse-glow 3.2s ease-in-out infinite;
  }
</style>
