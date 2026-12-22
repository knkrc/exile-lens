<script lang="ts">
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import Icon from "$lib/components/Icon.svelte";
  import Tx from "$lib/components/Tx.svelte";
  import BuildDetail from "./BuildDetail.svelte";
  import { t } from "$lib/i18n";
  import { api, artUrl, errorCode, timeAgo, type FoundBuild, type FoundListing, type GemArt } from "$lib/api";

  let data = $state<FoundListing | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let query = $state("");
  let cls = $state<string | null>(null);
  let openId = $state<string | null>(null);
  let icons = $state.raw(new Map<string, GemArt | null>());

  async function load() {
    loading = true;
    error = null;
    try {
      data = await api.discoverList();
      const names = [...new Set(data.builds.map((b) => b.mainSkill))];
      api
        .gemArt(names.map((name) => ({ skillId: "", gemId: "", name })))
        .then((a) => (icons = new Map(names.map((n, i) => [n, a[i] ?? null]))))
        .catch(() => {});
    } catch (e) {
      error = errorCode(e);
    } finally {
      loading = false;
    }
  }
  onMount(load);

  const classes = $derived([...new Set(data?.builds.map((b) => b.className) ?? [])].sort());
  const shown = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return (data?.builds ?? []).filter((b) => {
      if (cls && b.className !== cls) return false;
      const hay = `${b.mainSkill} ${b.ascendancy} ${b.className}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    });
  });
  const hot = $derived(shown.filter((b) => b.hot != null));
  const rest = $derived(shown.filter((b) => b.hot == null));
  const openBuild = $derived(data?.builds.find((b) => b.id === openId) ?? null);

  const entryOf = (b: FoundBuild) => ({
    id: b.id,
    name: `${b.mainSkill} ${b.ascendancy || b.className}`,
    source: b.url,
    added: b.seen,
    summary: {
      className: b.className,
      ascendancy: b.ascendancy,
      level: b.level,
      mainSkill: b.mainSkill,
      specs: 0,
      items: 0,
      hasNotes: false,
    },
  });

  const sites = [
    { name: "Mobalytics", color: "#7c6cf2", url: "https://mobalytics.gg/poe-2/builds" },
    { name: "Maxroll", color: "#e2853a", url: "https://maxroll.gg/poe2/build-guides" },
    { name: "poe.ninja", color: "#c9a65e", url: "https://poe.ninja/poe2/builds" },
  ];
  const openSite = (url: string) => api.openGuide(url).catch((e) => (error = errorCode(e)));
</script>

{#snippet cards(list: FoundBuild[])}
  <div class="grid">
    {#each list as b, i (b.id)}
      {@render card(b, i)}
    {/each}
  </div>
{/snippet}

{#snippet card(b: FoundBuild, i: number)}
  <button class="card entry" onclick={() => (openId = b.id)} in:fly={{ y: 8, duration: 240, delay: Math.min(i, 12) * 25 }}>
    <span class="sock">
      {#if icons.get(b.mainSkill)?.file}<img src={artUrl(icons.get(b.mainSkill)!.file!)} alt="" draggable="false" />{/if}
    </span>
    <span class="body" lang="en">
      <span class="skill">{b.mainSkill}</span>
      <span class="who">{b.ascendancy || b.className} · Level {b.level}</span>
      <span class="nums faint">
        {#if b.life && b.life !== "0"}<span>{b.life} Life</span>{/if}
        {#if b.energyShield && b.energyShield !== "0"}<span>{b.energyShield} ES</span>{/if}
        {#if b.dps}<span>{b.dps} DPS</span>{/if}
      </span>
    </span>
  </button>
{/snippet}

{#if openBuild}
  {#key openBuild.id}
    <BuildDetail entry={entryOf(openBuild)} remote following={false} onback={() => (openId = null)} onchange={() => {}} />
  {/key}
{:else}
  <div class="wrap" in:fade={{ duration: 180 }}>
    <header class="top">
      <div>
        <h1><Tx text={$t("discover.title")} /></h1>
        <p class="sub"><Tx text={$t("discover.desc")} /></p>
      </div>
      <button class="btn ghost" onclick={load} disabled={loading}>
        <span class={["spin", { on: loading }]}><Icon name="refresh" size={15} /></span>
        {$t("builds.refresh")}
      </button>
    </header>

    <div class="card sites">
      <div class="site-text">
        <b><Tx text={$t("discover.sites")} /></b>
        <span><Tx text={$t("discover.sitesDesc")} /></span>
      </div>
      <div class="site-btns">
        {#each sites as s}
          <button class="btn ghost" style="--c: {s.color}" onclick={() => openSite(s.url)}><i></i><span lang="en">{s.name}</span></button>
        {/each}
      </div>
    </div>

    <div class="filters">
      <input type="search" bind:value={query} placeholder={$t("discover.search")} />
      <div class="chips">
        <button class={["chip", { active: !cls }]} onclick={() => (cls = null)}>{$t("discover.all")}</button>
        {#each classes as c}
          <button class={["chip", { active: cls === c }]} onclick={() => (cls = cls === c ? null : c)} lang="en">{c}</button>
        {/each}
      </div>
    </div>

    {#if error || data?.stale}
      <div class="card err">{$t("discover.error")}{#if error}<span class="faint"> ({error})</span>{/if}</div>
    {/if}

    {#if !data && loading}
      <div class="grid">{#each Array(8) as _}<div class="skeleton sk"></div>{/each}</div>
    {:else if data}
      {#if hot.length}
        <h2 class="label"><Tx text={$t("discover.hot")} /></h2>
        {@render cards(hot)}
      {/if}
      {#if rest.length}
        <h2 class="label"><Tx text={$t("discover.recent")} /></h2>
        {@render cards(rest)}
      {/if}
      {#if !shown.length && !data.stale}<p class="none faint">{$t("discover.none")}</p>{/if}
      {#if data.fetchedAt}
        <p class="credit faint">
          {$t("discover.credit", { n: data.builds.length, ago: timeAgo(new Date(data.fetchedAt * 1000).toISOString(), $t) })}
        </p>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
  }
  .top .btn {
    flex: none;
  }
  .sub {
    margin: 4px 0 0;
    color: var(--text-dim);
    font-size: 13px;
  }
  .sites {
    padding: 12px 16px;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px 20px;
  }
  .site-text {
    flex: 1 1 320px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .site-text b {
    color: var(--text);
    font-size: 13.5px;
  }
  .site-btns {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .site-btns i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--c);
  }
  .filters {
    display: flex;
    gap: 12px;
    align-items: center;
    flex-wrap: wrap;
  }
  .filters input {
    width: 240px;
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip {
    padding: 4px 11px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: none;
    color: var(--text-dim);
    font-size: 12px;
    cursor: pointer;
    transition:
      color 150ms ease,
      border-color 150ms ease;
  }
  .chip:hover,
  .chip.active {
    color: var(--gold-bright);
    border-color: var(--gold-dim);
  }
  h2.label {
    margin: 6px 0 -4px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
    gap: 10px;
  }
  .sk {
    height: 84px;
    border-radius: 8px;
  }
  .entry {
    padding: 12px 14px;
    display: flex;
    align-items: center;
    gap: 13px;
    text-align: left;
    cursor: pointer;
    color: inherit;
    font: inherit;
    min-width: 0;
    transition:
      transform 200ms var(--ease-out),
      border-color 200ms ease,
      box-shadow 200ms ease;
  }
  .entry:hover {
    transform: translateY(-2px);
    border-color: var(--gold-dim);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  }
  .sock {
    flex: none;
    width: 46px;
    height: 46px;
    border-radius: 50%;
    border: 2px solid var(--gold-dim);
    background: radial-gradient(circle, #1a1613, #0a0908);
    overflow: hidden;
  }
  .sock img {
    width: 100%;
    height: 100%;
    display: block;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  .skill {
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--gold-bright);
    font-size: 14.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who {
    font-size: 12.5px;
  }
  .nums {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 9px;
    font-size: 11.5px;
  }
  .err {
    padding: 11px 16px;
    color: var(--bad);
    font-size: 13px;
  }
  .none {
    text-align: center;
    padding: 24px;
  }
  .credit {
    font-size: 11.5px;
    margin: 2px 0 0;
  }
</style>
