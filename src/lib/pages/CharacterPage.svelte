<script lang="ts">
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import Tx from "$lib/components/Tx.svelte";
  import CampaignStats from "$lib/components/char/CampaignStats.svelte";
  import LevelingStats from "$lib/components/char/LevelingStats.svelte";
  import MappingStats from "$lib/components/char/MappingStats.svelte";
  import { t } from "$lib/i18n";
  import { api, type CharStats } from "$lib/api";
  import { fmtDur, fmtWhen, localNow } from "$lib/charfmt";
  import { zones } from "$lib/campaign/route";

  type Sub = "campaign" | "leveling" | "mapping";
  const SUBS: Sub[] = ["campaign", "leveling", "mapping"];

  let stats = $state<CharStats | null>(null);
  let error = $state<string | null>(null);
  let picked = $state<string | null>(null);
  let sub = $state<Sub>("leveling");

  async function load() {
    try {
      stats = await api.characterStats();
      error = null;
    } catch (e) {
      // Uygulama açılırken arka uç henüz hazır olmayabilir: kısa süre sonra tekrar dene
      if (String(e).includes("not-ready")) setTimeout(load, 700);
      else error = String(e);
    }
  }

  onMount(() => {
    load();
    // Log açıkken her 15 sn'de yeni satırlar okunur (sadece eklenen kısım)
    const id = setInterval(load, 15000);
    return () => clearInterval(id);
  });

  const chars = $derived(stats?.characters ?? []);
  // Seçim yoksa şu an oynanan, o da yoksa en son oynanan karakter
  const c = $derived(
    chars.find((x) => x.name === picked) ?? chars.find((x) => x.active) ?? chars[0] ?? null,
  );

  const names = $derived.by(() => {
    const m = new Map<string, string>(zones.map((z) => [z.id, z.name]));
    for (const a of c?.acts ?? []) for (const z of a.zones) if (z.name !== z.id) m.set(z.id, z.name);
    for (const r of c?.maps ?? []) if (r.name !== r.id) m.set(r.id, r.name);
    return m;
  });
  const zoneName = (id: string | null) => (id ? (names.get(id) ?? id) : "—");
</script>

<section class="page">
  <header in:fly={{ y: -8, duration: 300 }}>
    <h1><Tx text={$t("char.title")} /></h1>
    <p class="sub">{$t("char.desc")}</p>
  </header>

  {#if !stats && !error}
    <div class="card msg" in:fade>{$t("char.reading")}</div>
  {:else if error}
    <div class="card msg bad">{error}</div>
  {:else if stats && !stats.logPath}
    <div class="card msg">{$t("char.noLog")}</div>
  {:else if !c}
    <div class="card msg">{$t("char.none")}</div>
  {:else}
    <div class="card ornate hero" in:fly={{ y: 10, duration: 300 }}>
      <div class="avatar">
        <span class="init">{c.name.slice(0, 1).toUpperCase()}</span>
        <span class="lvl">{c.level}</span>
      </div>
      <div class="who">
        <div class="nm">
          <span class="name" lang="en">{c.name}</span>
          <span class="cls" lang="en">{c.class}</span>
        </div>
        <div class="seen">
          {#if c.active && localNow() - (stats?.logEnd ?? 0) < 15 * 60}
            <span class="live"><span class="dot"></span>{$t("char.active")}</span>
          {:else}
            {$t("char.lastSeen", { when: $fmtWhen(c.lastSeen) })}
          {/if}
        </div>
      </div>
      <div class="kpis">
        <div><span class="label">{$t("char.play")}</span><b>{$fmtDur(c.play)}</b></div>
        <div><span class="label">{$t("char.deaths")}</span><b>{c.deaths}</b></div>
      </div>
      {#if chars.length > 1}
        <label class="pick">
          <span class="label">{$t("char.pick")}</span>
          <select value={c.name} onchange={(e) => (picked = e.currentTarget.value)}>
            {#each chars as x (x.name)}
              <option value={x.name}>{x.name} · {x.class} {x.level}</option>
            {/each}
          </select>
        </label>
      {/if}
    </div>

    <nav class="subs">
      {#each SUBS as s}
        <button class={["st", { active: sub === s }]} onclick={() => (sub = s)}>
          {$t(`char.tab.${s}`)}
          {#if sub === s}<span class="ul" in:fade={{ duration: 150 }}></span>{/if}
        </button>
      {/each}
    </nav>

    {#key sub + c.name}
      <div class="content" in:fly={{ y: 8, duration: 260 }}>
        {#if sub === "campaign"}
          <CampaignStats {c} />
        {:else if sub === "leveling"}
          <LevelingStats {c} {zoneName} />
        {:else}
          <MappingStats {c} />
        {/if}
      </div>
    {/key}
  {/if}
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    padding-right: 4px;
  }
  h1 {
    font-size: 26px;
    color: var(--gold-bright);
  }
  .sub {
    margin: 4px 0 0;
    color: var(--text-dim);
  }
  .msg {
    padding: 18px;
    color: var(--text-dim);
  }
  .msg.bad {
    color: var(--bad);
  }
  .hero {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 16px 20px;
    flex-wrap: wrap;
  }
  .avatar {
    position: relative;
    width: 60px;
    height: 60px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: radial-gradient(circle at 35% 30%, #3a2f22, #15110d);
    border: 2px solid var(--gold);
    box-shadow: 0 0 18px rgba(201, 166, 94, 0.25);
  }
  .init {
    font-family: var(--font-display);
    font-size: 26px;
    color: var(--gold-bright);
  }
  .lvl {
    position: absolute;
    bottom: -9px;
    left: 50%;
    transform: translateX(-50%);
    min-width: 26px;
    padding: 1px 6px;
    border-radius: 9px;
    background: var(--bg-0);
    border: 1px solid var(--gold);
    font-size: 12px;
    font-weight: 700;
    text-align: center;
    color: var(--gold-bright);
  }
  .who {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .nm {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .name {
    font-family: var(--font-display);
    font-size: 21px;
    color: var(--text);
  }
  .cls {
    padding-left: 10px;
    border-left: 1px solid var(--line-strong);
    color: var(--gold);
    font-weight: 600;
  }
  .seen {
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .live {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--good);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--good);
    animation: pulse 1.8s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  .kpis {
    display: flex;
    gap: 22px;
    margin-left: auto;
  }
  .kpis div,
  .pick {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .kpis b {
    font-family: var(--font-display);
    font-size: 18px;
    color: var(--text);
  }
  .pick select {
    min-width: 200px;
  }
  .subs {
    display: flex;
    gap: 4px;
    border-bottom: 1px solid var(--line);
  }
  .st {
    position: relative;
    padding: 8px 18px 10px;
    background: none;
    border: 0;
    color: var(--text-dim);
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
    transition: color 150ms ease;
  }
  .st:hover,
  .st.active {
    color: var(--gold-bright);
  }
  .ul {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: -1px;
    height: 2px;
    border-radius: 2px;
    background: var(--gold);
    box-shadow: 0 0 8px rgba(201, 166, 94, 0.6);
  }
  .content {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding-bottom: 8px;
  }
</style>
