<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import Icon from "$lib/components/Icon.svelte";
  import { t, locale } from "$lib/i18n";
  import { settings } from "$lib/stores";
  import { api, errorCode, timeAgo, type Popularity, type BuildLeague } from "$lib/api";

  let data = $state<Popularity | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let leagueUrl = $state<string | null>(null);
  let selected = $state<string | null>(null);
  let grown = $state(false);

  async function load(force = false) {
    loading = true;
    error = null;
    try {
      data = await api.buildPopularity(force);
      if (!leagueUrl || !data.leagues.some((l) => l.url === leagueUrl)) {
        const wanted = $settings?.league;
        leagueUrl = (data.leagues.find((l) => l.name === wanted) ?? data.leagues[0])?.url ?? null;
      }
    } catch (e) {
      error = errorCode(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    load();
  });

  const league = $derived(data?.leagues.find((l) => l.url === leagueUrl) ?? null);
  const selStat = $derived(league?.classes.find((x) => x.class === selected) ?? null);
  const top = $derived(league ? Math.max(...league.classes.map((c) => c.percentage), 1) : 1);
  const nf = $derived(new Intl.NumberFormat($locale === "tr" ? "tr-TR" : "en-US"));

  // Barların 0'dan büyüyerek gelmesi için lig değişince bir kare bekle
  $effect(() => {
    void leagueUrl;
    grown = false;
    selected = null;
    const id = requestAnimationFrame(() => requestAnimationFrame(() => (grown = true)));
    return () => cancelAnimationFrame(id);
  });

  function leagueLabel(l: BuildLeague, all: BuildLeague[]): string {
    if (l.name === "Standard") return "Standard";
    const base = all.find((x) => !x.hardcore && !x.ssf && x.name !== "Standard")?.name;
    const prefix = base ? l.name.replace(base, "").trim() : "";
    return prefix || $t("builds.league.sc");
  }

  const ninjaClassUrl = (cls: string) =>
    `https://poe.ninja/poe2/builds/${league?.url ?? ""}?class=${encodeURIComponent(cls)}`;

  const guides = $derived([
    {
      site: "Mobalytics",
      color: "#7c6cf2",
      links: [
        { title: "builds.g.mobaTier", desc: "builds.g.mobaTierDesc", url: "https://mobalytics.gg/poe-2/tier-list" },
        { title: "builds.g.mobaBuilds", desc: "builds.g.mobaBuildsDesc", url: "https://mobalytics.gg/poe-2/builds" },
      ],
    },
    {
      site: "Maxroll",
      color: "#e2853a",
      links: [
        { title: "builds.g.maxBuilds", desc: "builds.g.maxBuildsDesc", url: "https://maxroll.gg/poe2/build-guides" },
        {
          title: "builds.g.mobaTier",
          desc: "builds.g.mobaTierDesc",
          url: "https://maxroll.gg/poe2/tierlists/league-starter-build-tier-list",
        },
      ],
    },
    {
      site: "poe.ninja",
      color: "#c9a65e",
      links: [
        {
          title: "builds.g.ninjaAll",
          desc: "builds.g.ninjaAllDesc",
          url: `https://poe.ninja/poe2/builds/${league?.url ?? ""}`,
        },
      ],
    },
  ]);

  async function open(url: string, external = false) {
    try {
      await api.openGuide(url, external);
    } catch (e) {
      error = errorCode(e);
    }
  }
</script>

<section class="page">
  <header class="top" in:fly={{ y: -8, duration: 300 }}>
    <div>
      <h1><Tx text={$t("builds.title")} /></h1>
      {#if league && data}
        <p class="sub" in:fade>
          {$t("builds.source", {
            n: nf.format(league.total),
            ago: timeAgo(new Date(data.fetchedAt * 1000).toISOString(), $t),
          })}
        </p>
      {/if}
    </div>
    <button class="btn ghost" onclick={() => load(true)} disabled={loading} title={$t("builds.refresh")}>
      <span class={["spin", { on: loading }]}><Icon name="refresh" size={15} /></span>
      {$t("builds.refresh")}
    </button>
  </header>

  {#if data && data.leagues.length}
    <nav class="leagues">
      {#each data.leagues as l (l.url)}
        <button class={["lg", { active: l.url === leagueUrl }]} onclick={() => (leagueUrl = l.url)}>
          {leagueLabel(l, data.leagues)}
        </button>
      {/each}
    </nav>
  {/if}

  {#if error}
    <div class="err card" in:fly={{ y: 6, duration: 250 }}>
      <span>{$t("builds.error")} <span class="faint">({error})</span></span>
      <button class="btn ghost" onclick={() => load(true)}>{$t("common.retry")}</button>
    </div>
  {/if}

  <div class="grid">
    <div class="card ornate list">
      <span class="label"><Tx text={$t("builds.top")} /></span>
      {#if !data && loading}
        {#each Array(8) as _}
          <div class="skeleton row-sk"></div>
        {/each}
      {:else if league}
        {#key league.url}
          <ol>
            {#each league.classes as c, i (c.class)}
              <li in:fly={{ x: -10, duration: 260, delay: i * 35 }}>
                <button
                  class={["row", { sel: selected === c.class }]}
                  onclick={() => (selected = selected === c.class ? null : c.class)}
                >
                  <span class={["rank", { gold: i < 3 }]}>{i + 1}</span>
                  <span class="name" lang="en">{c.class}</span>
                  <span class="bar">
                    <span
                      class="fill"
                      style="width: {grown ? (c.percentage / top) * 100 : 0}%; transition-delay: {i * 40}ms"
                    ></span>
                  </span>
                  <span class="pct">{c.percentage.toFixed(1)}%</span>
                  <span
                    class={["trend", c.trend > 0 ? "up" : c.trend < 0 ? "down" : "flat"]}
                    title={c.trend > 0 ? $t("builds.rising") : c.trend < 0 ? $t("builds.falling") : ""}
                  >
                    {#if c.trend > 0}<Icon name="up" size={14} />{:else if c.trend < 0}<Icon
                        name="down"
                        size={14}
                      />{/if}
                  </span>
                </button>
              </li>
            {/each}
          </ol>
        {/key}
      {/if}
    </div>

    <div class="side">
      <div class="card sel-card">
        <span class="label"><Tx text={$t("builds.selected")} /></span>
        {#if selected && league}
          {#key selected}
            <div class="sel-body" in:fly={{ y: 6, duration: 240 }}>
              <div class="sel-head">
                <span class="sel-name" lang="en">{selected}</span>
                {#if selStat}
                  <span class="faint">
                    {$t("builds.chars", { n: nf.format(Math.round((league.total * selStat.percentage) / 100)) })}
                  </span>
                {/if}
              </div>
              <div class="link-row">
                <button class="link main" onclick={() => open(ninjaClassUrl(selected!))}>
                  <span class="lt">{$t("builds.ninjaClass", { cls: selected })}</span>
                  <span class="ld">{$t("builds.ninjaClassHint")}</span>
                </button>
                <button
                  class="ext"
                  title={$t("builds.openExternal")}
                  onclick={() => open(ninjaClassUrl(selected!), true)}
                >
                  <Icon name="external" size={15} />
                </button>
              </div>
            </div>
          {/key}
        {:else}
          <p class="faint hint">{$t("builds.pickHint")}</p>
        {/if}
      </div>

      <div class="card guides">
        <span class="label"><Tx text={$t("builds.guides")} /></span>
        {#each guides as g, gi}
          <div class="site" in:fly={{ y: 8, duration: 260, delay: 80 + gi * 60 }}>
            <span class="site-name" style="--c: {g.color}">{g.site}</span>
            {#each g.links as l}
              <div class="link-row">
                <button class="link" onclick={() => open(l.url)} title={$t("builds.openIn")}>
                  <span class="lt">{$t(l.title as any)}</span>
                  <span class="ld">{$t(l.desc as any)}</span>
                </button>
                <button class="ext" title={$t("builds.openExternal")} onclick={() => open(l.url, true)}>
                  <Icon name="external" size={15} />
                </button>
              </div>
            {/each}
          </div>
        {/each}
        <p class="faint note">{$t("builds.guidesNote")}</p>
      </div>
    </div>
  </div>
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
  .sub {
    margin: 4px 0 0;
    color: var(--text-faint);
    font-size: 13px;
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

  .leagues {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .lg {
    border: 1px solid var(--line);
    background: var(--bg-1);
    color: var(--text-dim);
    padding: 6px 14px;
    border-radius: 99px;
    font-size: 13px;
    transition:
      color 200ms ease,
      border-color 200ms ease,
      background 200ms ease;
  }
  .lg:hover {
    color: var(--text);
  }
  .lg.active {
    color: var(--gold-bright);
    border-color: rgba(201, 166, 94, 0.5);
    background: rgba(201, 166, 94, 0.12);
  }

  .err {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 14px;
    color: var(--bad);
    border-color: rgba(217, 101, 75, 0.4);
  }

  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
    gap: 16px;
    min-height: 0;
    flex: 1;
  }
  .list,
  .side {
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
  }
  .list {
    padding: 14px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .list .label {
    padding: 0 6px 4px;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .row-sk {
    height: 34px;
    border-radius: 8px;
  }
  .row {
    width: 100%;
    display: grid;
    grid-template-columns: 22px minmax(150px, 1.7fr) minmax(40px, 1fr) 48px 16px;
    align-items: center;
    gap: 10px;
    padding: 8px 8px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    text-align: left;
    color: var(--text);
    transition:
      background 180ms ease,
      border-color 180ms ease;
  }
  .row:hover {
    background: rgba(255, 255, 255, 0.03);
  }
  .row.sel {
    background: rgba(201, 166, 94, 0.1);
    border-color: rgba(201, 166, 94, 0.35);
  }
  .rank {
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--text-faint);
    text-align: center;
  }
  .rank.gold {
    color: var(--gold);
  }
  .name {
    font-weight: 600;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bar {
    height: 6px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.05);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: 99px;
    background: linear-gradient(90deg, var(--gold-dim), var(--gold-bright));
    box-shadow: 0 0 10px rgba(201, 166, 94, 0.35);
    transition: width 700ms var(--ease-out);
  }
  .pct {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    text-align: right;
    color: var(--text-dim);
  }
  .trend {
    display: inline-flex;
    justify-content: center;
  }
  .trend.up {
    color: var(--good);
  }
  .trend.down {
    color: var(--bad);
  }

  .side {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .sel-card,
  .guides {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .hint {
    margin: 0;
  }
  .sel-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .sel-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
  }
  .sel-name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 17px;
    color: var(--gold-bright);
  }
  .site {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .site-name {
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--c);
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .site-name::before {
    content: "";
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--c);
    box-shadow: 0 0 8px var(--c);
  }
  .link-row {
    display: flex;
    gap: 6px;
  }
  .link {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    text-align: left;
    padding: 9px 12px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--bg-1);
    color: var(--text);
    transition:
      border-color 180ms ease,
      background 180ms ease,
      transform 180ms var(--ease-out);
  }
  .link:hover {
    border-color: rgba(201, 166, 94, 0.45);
    background: rgba(201, 166, 94, 0.06);
    transform: translateX(2px);
  }
  .link.main {
    border-color: rgba(201, 166, 94, 0.4);
  }
  .lt {
    font-weight: 600;
    font-size: 13.5px;
  }
  .ld {
    font-size: 12px;
    color: var(--text-faint);
  }
  .ext {
    flex-shrink: 0;
    width: 38px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--bg-1);
    color: var(--text-dim);
    transition:
      color 180ms ease,
      border-color 180ms ease;
  }
  .ext:hover {
    color: var(--gold-bright);
    border-color: rgba(201, 166, 94, 0.45);
  }
  .faint {
    color: var(--text-faint);
    font-size: 12px;
  }
  .note {
    margin: 2px 0 0;
    font-style: italic;
  }
</style>
