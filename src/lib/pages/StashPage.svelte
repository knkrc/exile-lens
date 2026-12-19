<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { onMount } from "svelte";
  import { fly, fade, scale } from "svelte/transition";
  import Icon from "$lib/components/Icon.svelte";
  import { t, locale } from "$lib/i18n";
  import { settings, saveSettings } from "$lib/stores";
  import {
    api,
    errorCode,
    timeAgo,
    currencyShort,
    type AccountListings,
    type AccountListing,
  } from "$lib/api";

  let data = $state<AccountListings | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let activeTab = $state<string | null>(null);
  let selectedId = $state<string | null>(null);
  let hoverId = $state<string | null>(null);
  let accountInput = $state("");

  const hasAccount = $derived(!!$settings?.accountName?.trim());

  async function load(force = false) {
    // Aynı anda ikinci bir arama başlatma: trade limitini boşa harcar.
    if (!hasAccount || loading) return;
    loading = true;
    error = null;
    try {
      data = await api.accountListings(force);
      if (!activeTab || !tabs.some((x) => x.name === activeTab)) activeTab = tabs[0]?.name ?? null;
      if (selectedId && !data.listings.some((l) => l.id === selectedId)) selectedId = null;
    } catch (e) {
      error = errorCode(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    // Ayarlar geç yüklenebilir ya da hesap adı değişebilir; ikisinde de tek kez yükle.
    let lastAccount: string | null = null;
    return settings.subscribe((s) => {
      const acc = s?.accountName?.trim() ?? "";
      if (!acc || acc === lastAccount) return;
      const changed = lastAccount !== null;
      lastAccount = acc;
      if (changed) data = null;
      load(changed);
    });
  });

  async function saveAccount() {
    const v = accountInput.trim();
    if (!v || !$settings) return;
    accountInput = "";
    await saveSettings({ ...$settings, accountName: v });
  }

  type TabInfo = { name: string; items: AccountListing[]; valueEx: number };
  const tabs = $derived.by<TabInfo[]>(() => {
    if (!data) return [];
    const m = new Map<string, TabInfo>();
    for (const l of data.listings) {
      const name = l.tab || "—";
      const t = m.get(name) ?? { name, items: [], valueEx: 0 };
      t.items.push(l);
      t.valueEx += l.priceEx ?? 0;
      m.set(name, t);
    }
    return [...m.values()].sort((a, b) => b.valueEx - a.valueEx);
  });

  const tab = $derived(tabs.find((x) => x.name === activeTab) ?? tabs[0] ?? null);
  const placed = $derived(tab?.items.filter((l) => l.x !== null && l.y !== null) ?? []);
  const unplaced = $derived(tab?.items.filter((l) => l.x === null || l.y === null) ?? []);
  // Normal/premium tab 12x12, quad tab 24x24.
  const gridSize = $derived(
    placed.some((l) => (l.x ?? 0) + l.w > 12 || (l.y ?? 0) + l.h > 12) ? 24 : 12,
  );
  const byValue = $derived(
    [...(tab?.items ?? [])].sort((a, b) => (b.priceEx ?? -1) - (a.priceEx ?? -1)),
  );
  const selected = $derived(
    data?.listings.find((l) => l.id === (hoverId ?? selectedId)) ?? null,
  );
  const unpricedCount = $derived(data?.listings.filter((l) => l.priceEx === null).length ?? 0);

  const nf = $derived(new Intl.NumberFormat($locale === "tr" ? "tr-TR" : "en-US", { maximumFractionDigits: 1 }));
  const nf2 = $derived(new Intl.NumberFormat($locale === "tr" ? "tr-TR" : "en-US", { maximumFractionDigits: 2 }));

  function priceText(l: AccountListing): string {
    if (!l.price) return "—";
    return `${nf2.format(l.price.amount)} ${currencyShort[l.price.currency] ?? l.price.currency}`;
  }

  function title(l: AccountListing): string {
    return l.name ? `${l.name} ${l.typeLine}` : l.typeLine;
  }

  function errorText(code: string): string {
    if (code.startsWith("rate-limited:")) return $t("stash.rateLimited", { n: code.split(":")[1] });
    if (code === "no-account") return $t("stash.err.no-account");
    return `${$t("stash.error")} (${code})`;
  }

  async function openTrade() {
    if (!data) return;
    try {
      await api.openGuide(data.tradeUrl, true);
    } catch (e) {
      error = errorCode(e);
    }
  }
</script>

<section class="page">
  <header class="top" in:fly={{ y: -8, duration: 300 }}>
    <div>
      <h1><Tx text={$t("stash.title")} /></h1>
      {#if data}
        <p class="sub" in:fade>
          {$t("stash.sub", {
            league: data.league,
            n: data.total,
            ago: timeAgo(new Date(data.fetchedAt * 1000).toISOString(), $t),
          })}
        </p>
      {:else}
        <p class="sub">{$t("stash.desc")}</p>
      {/if}
    </div>
    {#if hasAccount}
      <div class="actions">
        {#if data}
          <button class="btn ghost" onclick={openTrade}>
            <Icon name="external" size={15} />{$t("stash.openTrade")}
          </button>
        {/if}
        <button class="btn ghost" onclick={() => load(true)} disabled={loading}>
          <span class={["spin", { on: loading }]}><Icon name="refresh" size={15} /></span>
          {$t("stash.refresh")}
        </button>
      </div>
    {/if}
  </header>

  {#if !hasAccount}
    <div class="card ornate need" in:fly={{ y: 10, duration: 320 }}>
      <Icon name="key" size={22} />
      <div class="need-body">
        <h2><Tx text={$t("stash.needAccount")} /></h2>
        <p class="faint">{$t("stash.needAccountHint")}</p>
        <form
          class="acc-row"
          onsubmit={(e) => {
            e.preventDefault();
            saveAccount();
          }}
        >
          <input
            bind:value={accountInput}
            placeholder={$t("stash.accountPlaceholder")}
            autocomplete="off"
            spellcheck="false"
          />
          <button class="btn" type="submit" disabled={!accountInput.trim()}>{$t("common.save")}</button>
        </form>
      </div>
    </div>
  {:else}
    {#if error}
      <div class="err card" in:fly={{ y: 6, duration: 250 }}>
        <span>{errorText(error)}</span>
        <button class="btn ghost" onclick={() => load(true)}>{$t("common.retry")}</button>
      </div>
    {/if}

    {#if !data && loading}
      <div class="card loading" in:fade>
        <span class="spin on"><Icon name="refresh" size={16} /></span>
        {$t("stash.loading")}
      </div>
    {:else if data && data.listings.length === 0}
      <div class="card ornate empty" in:fly={{ y: 10, duration: 320 }}>
        <Icon name="chest" size={28} />
        <h2><Tx text={$t("stash.empty")} /></h2>
        <p class="faint">{$t("stash.emptyHint")}</p>
      </div>
    {:else if data}
      <div class="stats">
        <div class="card stat" in:fly={{ y: 10, duration: 320 }}>
          <span class="label"><Tx text={$t("stash.totalValue")} /></span>
          <div class="big">
            {#if data.divineEx && data.totalEx >= data.divineEx}
              {nf2.format(data.totalEx / data.divineEx)} <small>div</small>
              <span class="alt">≈ {nf.format(data.totalEx)} ex</span>
            {:else}
              {nf.format(data.totalEx)} <small>ex</small>
            {/if}
          </div>
          {#if unpricedCount > 0}<span class="faint small">{$t("stash.unpriced", { n: unpricedCount })}</span>{/if}
        </div>
        <div class="card stat" in:fly={{ y: 10, duration: 320, delay: 60 }}>
          <span class="label"><Tx text={$t("stash.listings")} /></span>
          <div class="big">{data.total}</div>
        </div>
        <div class="card stat" in:fly={{ y: 10, duration: 320, delay: 120 }}>
          <span class="label"><Tx text={$t("stash.tabs")} /></span>
          <div class="big">{tabs.length}</div>
        </div>
      </div>

      <nav class="tabs">
        {#each tabs as x (x.name)}
          <button class={["tb", { active: x.name === tab?.name }]} onclick={() => (activeTab = x.name)}>
            <span lang="en">{x.name}</span>
            <span class="count">{x.items.length}</span>
          </button>
        {/each}
      </nav>

      <div class="grid">
        <div class="card ornate board-wrap">
          {#key tab?.name}
            <div
              class="board"
              style="--n: {gridSize}"
              in:scale={{ start: 0.98, duration: 260 }}
              onmouseleave={() => (hoverId = null)}
              role="presentation"
            >
              {#each placed as l, i (l.id)}
                <button
                  class={["item", `r-${l.rarity}`, { sel: l.id === selectedId }]}
                  style="grid-column: {(l.x ?? 0) + 1} / span {l.w}; grid-row: {(l.y ?? 0) + 1} / span {l.h}; --d: {i * 18}ms"
                  onclick={() => (selectedId = l.id === selectedId ? null : l.id)}
                  onmouseenter={() => (hoverId = l.id)}
                  title={title(l)}
                >
                  {#if l.icon}<img src={l.icon} alt="" loading="lazy" draggable="false" />{/if}
                  {#if l.stack && l.stack > 1}<span class="stack">{l.stack}</span>{/if}
                  <span class="tag">{priceText(l)}</span>
                </button>
              {/each}
            </div>
          {/key}
          {#if unplaced.length}
            <p class="faint small">{$t("stash.noPosition")}: {unplaced.length}</p>
          {/if}
          <p class="note faint small">{$t("stash.note")}</p>
        </div>

        <div class="side">
          <div class="card detail">
            {#if selected}
              {#key selected.id}
                <div in:fade={{ duration: 160 }}>
                  <div class="d-head">
                    {#if selected.icon}<img src={selected.icon} alt="" />{/if}
                    <div>
                      <div class={["d-name", `rarity-${selected.rarity}`]} lang="en">
                        {selected.name || selected.typeLine}
                      </div>
                      {#if selected.name}<div class="d-base" lang="en">{selected.typeLine}</div>{/if}
                    </div>
                  </div>
                  <div class="d-price">
                    <span class="pv">{priceText(selected)}</span>
                    {#if selected.priceEx !== null && selected.price?.currency !== "exalted"}
                      <span class="faint">≈ {nf.format(selected.priceEx)} ex</span>
                    {/if}
                  </div>
                  <div class="d-meta faint small">
                    {#if selected.ilvl}<span>{$t("stash.ilvl")}: {selected.ilvl}</span>{/if}
                    <span>{$t("stash.listed")}: {timeAgo(selected.indexed, $t)}</span>
                    {#if selected.corrupted}<span class="bad">{$t("stash.corrupted")}</span>{/if}
                  </div>
                  {#if selected.mods.length}
                    <ul class="mods" lang="en">
                      {#each selected.mods as m, i (i)}
                        <li class={`m-${m.kind}`}>
                          {#if m.tier}<span class="tier">{m.tier}</span>{/if}
                          {m.text}
                        </li>
                      {/each}
                    </ul>
                  {/if}
                </div>
              {/key}
            {:else}
              <p class="faint pick">{$t("stash.pickHint")}</p>
            {/if}
          </div>

          <div class="card list">
            <span class="label"><Tx text={$t("stash.byValue")} /></span>
            <ol>
              {#each byValue as l (l.id)}
                <li>
                  <button
                    class={["row", { sel: l.id === selectedId }]}
                    onclick={() => (selectedId = l.id)}
                    onmouseenter={() => (hoverId = l.id)}
                    onmouseleave={() => (hoverId = null)}
                  >
                    <span class={["rname", `rarity-${l.rarity}`]} lang="en">{l.name || l.typeLine}</span>
                    <span class="rprice">{priceText(l)}</span>
                  </button>
                </li>
              {/each}
            </ol>
          </div>
        </div>
      </div>
    {/if}
  {/if}
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100%;
    min-height: 0;
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
  }
  h1 {
    font-size: 26px;
    color: var(--gold-bright);
  }
  h2 {
    font-size: 17px;
    color: var(--gold-bright);
    margin: 0;
  }
  .sub {
    margin: 4px 0 0;
    color: var(--text-faint);
    font-size: 13px;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .faint {
    color: var(--text-faint);
  }
  .small {
    font-size: 12px;
  }
  .bad {
    color: var(--bad);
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

  .need {
    display: flex;
    gap: 16px;
    padding: 20px 22px;
    color: var(--gold);
    max-width: 640px;
  }
  .need-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex: 1;
  }
  .need-body p {
    margin: 0;
    font-size: 13px;
  }
  .acc-row {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }
  .acc-row input {
    flex: 1;
  }

  .err {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 14px;
    color: var(--bad);
    border-color: rgba(217, 101, 75, 0.4);
  }
  .loading {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 16px;
    color: var(--text-dim);
    font-size: 13px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 8px;
    padding: 36px 24px;
    color: var(--gold);
  }
  .empty p {
    max-width: 520px;
    margin: 0;
    font-size: 13px;
  }

  .stats {
    display: grid;
    grid-template-columns: 1.6fr 1fr 1fr;
    gap: 12px;
  }
  .stat {
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .big {
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 700;
    color: var(--gold-bright);
    display: flex;
    align-items: baseline;
    gap: 6px;
    flex-wrap: wrap;
  }
  .big small {
    font-size: 13px;
    color: var(--gold);
  }
  .alt {
    font-family: var(--font-body);
    font-size: 13px;
    font-weight: 400;
    color: var(--text-faint);
  }

  .tabs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .tb {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    border: 1px solid var(--line);
    background: var(--bg-1);
    color: var(--text-dim);
    padding: 6px 12px;
    border-radius: 99px;
    font-size: 13px;
    transition:
      color 200ms ease,
      border-color 200ms ease,
      background 200ms ease;
  }
  .tb:hover {
    color: var(--text);
  }
  .tb.active {
    color: var(--gold-bright);
    border-color: rgba(201, 166, 94, 0.5);
    background: rgba(201, 166, 94, 0.12);
  }
  .count {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-dim);
  }

  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(280px, 360px);
    gap: 16px;
    min-height: 0;
    flex: 1;
  }
  .board-wrap {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    overflow: hidden;
    /* Izgara, kartın kalan yüksekliğine sığacak kadar büyür. */
    container-type: size;
  }
  .board {
    flex: none;
    width: min(100cqw, calc(100cqh - 46px), 640px);
    aspect-ratio: 1;
    display: grid;
    grid-template-columns: repeat(var(--n), 1fr);
    grid-template-rows: repeat(var(--n), 1fr);
    gap: 1px;
    padding: 1px;
    border-radius: 6px;
    background-color: #0d0b09;
    background-image:
      linear-gradient(rgba(201, 166, 94, 0.07) 1px, transparent 1px),
      linear-gradient(90deg, rgba(201, 166, 94, 0.07) 1px, transparent 1px);
    background-size: calc(100% / var(--n)) calc(100% / var(--n));
    border: 1px solid var(--line-strong);
    box-shadow: inset 0 0 30px rgba(0, 0, 0, 0.6);
  }
  .item {
    position: relative;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 3px;
    background: rgba(20, 30, 60, 0.35);
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0;
    animation: drop 380ms var(--ease-out) forwards;
    animation-delay: var(--d);
    transition:
      border-color 160ms ease,
      box-shadow 160ms ease,
      transform 160ms ease;
    overflow: hidden;
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-6px) scale(0.96);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .item img {
    max-width: 92%;
    max-height: 92%;
    object-fit: contain;
    pointer-events: none;
    filter: drop-shadow(0 2px 3px rgba(0, 0, 0, 0.6));
  }
  .item:hover,
  .item.sel {
    border-color: var(--gold);
    box-shadow:
      0 0 0 1px rgba(201, 166, 94, 0.4),
      0 0 14px rgba(201, 166, 94, 0.35);
    z-index: 2;
  }
  .item.r-rare {
    background: rgba(70, 70, 20, 0.22);
  }
  .item.r-unique {
    background: rgba(110, 50, 15, 0.28);
  }
  .item.r-magic {
    background: rgba(40, 40, 110, 0.28);
  }
  .tag {
    position: absolute;
    right: 1px;
    bottom: 1px;
    font-size: 9px;
    line-height: 1;
    padding: 2px 3px;
    border-radius: 3px;
    background: rgba(0, 0, 0, 0.75);
    color: var(--gold-bright);
    white-space: nowrap;
    pointer-events: none;
  }
  .stack {
    position: absolute;
    left: 2px;
    top: 1px;
    font-size: 10px;
    font-weight: 700;
    color: #fff;
    text-shadow: 0 1px 2px #000;
  }
  .note {
    margin: 0;
  }

  .side {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  .detail {
    padding: 14px 16px;
    min-height: 120px;
  }
  .pick {
    margin: 0;
    font-size: 13px;
  }
  .d-head {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .d-head img {
    width: 44px;
    height: 44px;
    object-fit: contain;
  }
  .d-name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 15px;
  }
  .d-base {
    font-size: 13px;
    color: var(--text-dim);
  }
  .d-price {
    margin-top: 10px;
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .pv {
    font-size: 18px;
    font-weight: 700;
    color: var(--gold-bright);
  }
  .d-meta {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
    margin-top: 4px;
  }
  .mods {
    list-style: none;
    margin: 10px 0 0;
    padding: 10px 0 0;
    border-top: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 13px;
    color: var(--r-magic);
  }
  .mods li {
    display: flex;
    gap: 6px;
    align-items: baseline;
  }
  .m-implicit {
    color: var(--mod-implicit);
  }
  .m-rune,
  .m-enchant {
    color: var(--mod-rune);
  }
  .m-desecrated {
    color: var(--mod-desecrated);
  }
  .m-fractured {
    color: var(--mod-fractured);
  }
  .tier {
    flex: none;
    font-size: 10px;
    padding: 1px 5px;
    border-radius: 4px;
    border: 1px solid var(--line-strong);
    color: var(--text-dim);
  }

  .list {
    padding: 12px 10px;
    min-height: 0;
    overflow-y: auto;
    flex: 1;
  }
  .list .label {
    padding: 0 6px 6px;
    display: block;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .row {
    width: 100%;
    display: flex;
    justify-content: space-between;
    gap: 10px;
    padding: 7px 8px;
    border: 1px solid transparent;
    border-radius: 7px;
    background: transparent;
    text-align: left;
    color: var(--text);
    font-size: 13px;
    transition: background 160ms ease;
  }
  .row:hover {
    background: rgba(255, 255, 255, 0.03);
  }
  .row.sel {
    background: rgba(201, 166, 94, 0.1);
    border-color: rgba(201, 166, 94, 0.35);
  }
  .rname {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rprice {
    flex: none;
    color: var(--gold-bright);
  }

  @media (max-width: 1000px) {
    .grid {
      grid-template-columns: 1fr;
    }
  }
</style>
