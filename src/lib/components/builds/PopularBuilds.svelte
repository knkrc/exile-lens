<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { fly } from "svelte/transition";
  import Icon from "$lib/components/Icon.svelte";
  import { t, type Key } from "$lib/i18n";
  import { api, errorCode } from "$lib/api";

  // Popülerlik sayıları sitelerin kendi sayfasında görünür; hiçbirinden veri
  // çekilmez (poe.ninja'nın build verisi dış uygulamalara kapalı).
  const sites: { site: string; color: string; links: { title: Key; desc: Key; url: string }[] }[] = [
    {
      site: "poe.ninja",
      color: "#c9a65e",
      links: [{ title: "builds.g.ninjaAll", desc: "builds.g.ninjaAllDesc", url: "https://poe.ninja/poe2/builds" }],
    },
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
        {
          title: "builds.g.mobaTier",
          desc: "builds.g.maxTierDesc",
          url: "https://maxroll.gg/poe2/tierlists/league-starter-build-tier-list",
        },
        { title: "builds.g.maxBuilds", desc: "builds.g.maxBuildsDesc", url: "https://maxroll.gg/poe2/build-guides" },
      ],
    },
  ];

  let error = $state<string | null>(null);

  async function open(url: string, external = false) {
    error = null;
    try {
      await api.openGuide(url, external);
    } catch (e) {
      error = errorCode(e);
    }
  }
</script>

<section class="page">
  <header in:fly={{ y: -8, duration: 300 }}>
    <h1><Tx text={$t("builds.title")} /></h1>
    <p class="sub"><Tx text={$t("builds.desc")} /></p>
  </header>

  {#if error}
    <div class="err card" in:fly={{ y: 6, duration: 250 }}>
      {$t("builds.error")} <span class="faint">({error})</span>
    </div>
  {/if}

  <div class="grid">
    {#each sites as s, i (s.site)}
      <div class="card site" in:fly={{ y: 8, duration: 260, delay: 60 + i * 60 }}>
        <span class="site-name" style="--c: {s.color}" lang="en">{s.site}</span>
        {#each s.links as l (l.url)}
          <div class="link-row">
            <button class="link" onclick={() => open(l.url)} title={$t("builds.openIn")}>
              <span class="lt"><Tx text={$t(l.title)} /></span>
              <span class="ld"><Tx text={$t(l.desc)} /></span>
            </button>
            <button
              class="ext"
              title={$t("builds.openExternal")}
              aria-label={$t("builds.openExternal")}
              onclick={() => open(l.url, true)}
            >
              <Icon name="external" size={15} />
            </button>
          </div>
        {/each}
      </div>
    {/each}
  </div>
  <p class="note"><Tx text={$t("builds.guidesNote")} /></p>
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  h1 {
    font-size: 26px;
    color: var(--gold-bright);
  }
  .sub {
    margin: 4px 0 0;
    color: var(--text-dim);
    font-size: 13px;
  }
  .err {
    padding: 10px 14px;
    color: var(--bad);
    border-color: rgba(217, 101, 75, 0.4);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 14px;
    align-items: start;
  }
  .site {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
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
  .faint,
  .note {
    color: var(--text-faint);
    font-size: 12px;
  }
  .note {
    margin: 0;
  }
</style>
