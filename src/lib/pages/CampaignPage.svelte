<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { fly } from "svelte/transition";
  import { tick } from "svelte";
  import Icon from "$lib/components/Icon.svelte";
  import ZoneRow from "$lib/components/ZoneRow.svelte";
  import { t, locale } from "$lib/i18n";
  import { settings } from "$lib/stores";
  import { campaign } from "$lib/campaign/store";
  import { zones, acts, zoneIndex, progressIndex, levelGap, permanentRewards, type Zone } from "$lib/campaign/route";

  const st = $derived($campaign);
  const progress = $derived(progressIndex(st));
  const currentId = $derived(st?.areaId ?? null);
  const currentZone = $derived(currentId ? zones[zoneIndex.get(currentId) ?? -1] : undefined);
  const gap = $derived(levelGap(st?.charLevel ?? null, st?.areaLevel ?? null));

  /** Kullanıcı elle bir act seçmediyse mevcut act'i takip et */
  let manualAct = $state<number | null>(null);
  let lastAreaId: string | null = null;
  $effect(() => {
    if (currentId !== lastAreaId) {
      lastAreaId = currentId;
      manualAct = null;
      tick().then(scrollToCurrent);
    }
  });
  const followAct = $derived(
    currentZone?.act ?? (progress >= 0 ? zones[progress].act : acts[0]),
  );
  const act = $derived(manualAct ?? followAct);
  const actZones = $derived(zones.filter((z) => z.act === act));
  const actRewards = $derived(actZones.flatMap((z) => permanentRewards(z, $locale)));
  const actPos = $derived(acts.indexOf(act));

  let expanded = $state<string | null>(null);
  let listEl: HTMLDivElement | undefined = $state();

  function status(z: Zone): "done" | "current" | "next" {
    if (z.id === currentId) return "current";
    const i = zoneIndex.get(z.id)!;
    return i <= progress ? "done" : "next";
  }

  function scrollToCurrent() {
    listEl?.querySelector(".zone.current")?.scrollIntoView({ behavior: "smooth", block: "center" });
  }

  function actLabel(n: number) {
    return n === 7 ? $t("campaign.epilogue") : $t("campaign.act", { n });
  }
</script>

<section class="page">
  <header class="top" in:fly={{ y: -8, duration: 300 }}>
    <div>
      <h1><Tx text={$t("campaign.title")} /></h1>
      <p class="sub">
        {$t("campaign.widgetHint", { key: $settings?.hotkeyRouteToggle ?? "Ctrl+Shift+R" })}
      </p>
    </div>

    {#if st?.logFound}
      <div class="status card ornate" in:fly={{ x: 12, duration: 320 }}>
        {#if st.charClass}
          <div class="char">
            <span class="cls" lang="en">{st.charClass}</span>
            <span class="lvl">{$t("campaign.charLevel")} {st.charLevel}</span>
          </div>
        {/if}
        <div class="where">
          <span class="label"><Tx text={$t("campaign.current")} /></span>
          <span class="zname" lang="en">{st.areaName ?? currentZone?.name ?? "—"}</span>
        </div>
        {#if gap !== null}
          <span class={["gap", gap < -2 ? "bad" : gap > 4 ? "over" : "ok"]}>
            {gap < -2
              ? $t("campaign.underLevel", { n: -gap })
              : gap > 4
                ? $t("campaign.overLevel", { n: gap })
                : $t("campaign.onLevel")}
          </span>
        {/if}
      </div>
    {/if}
  </header>

  {#if st && !st.logFound}
    <div class="warn card" in:fly={{ y: 8, duration: 300 }}>
      <Icon name="map" size={18} />{$t("campaign.noLog")}
    </div>
  {:else if st && !st.areaId}
    <div class="warn card soft">{$t("campaign.waiting")}</div>
  {/if}

  <nav class="acts" style="--n: {acts.length}">
    <span class="pill-bg" style="transform: translateX({actPos * 100}%)"></span>
    {#each acts as a}
      <button
        class={["act", { active: a === act, reached: progress >= 0 && zones[progress].act >= a }]}
        onclick={() => (manualAct = a)}
      >
        {actLabel(a)}
      </button>
    {/each}
  </nav>

  {#key act}
    <div class="body" in:fly={{ x: 16, duration: 280 }}>
      {#if actRewards.length}
        <div class="act-rewards">
          <span class="label"><Tx text={$t("campaign.actRewards")} /></span>
          <div class="chips">
            {#each actRewards as r}<span class="chip">{r}</span>{/each}
          </div>
        </div>
      {/if}

      <div class="timeline" bind:this={listEl}>
        {#each actZones as z, i (z.id)}
          <ZoneRow
            zone={z}
            status={status(z)}
            index={i}
            open={status(z) === "current" || expanded === z.id}
            ontoggle={() => (expanded = expanded === z.id ? null : z.id)}
          />
        {/each}
      </div>
    </div>
  {/key}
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
  .status {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 10px 16px;
  }
  .char {
    display: flex;
    flex-direction: column;
    line-height: 1.2;
  }
  .cls {
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--gold-bright);
  }
  .lvl {
    font-size: 12px;
    color: var(--text-dim);
  }
  .where {
    display: flex;
    flex-direction: column;
    line-height: 1.25;
  }
  .zname {
    font-weight: 600;
  }
  .gap {
    font-size: 12px;
    padding: 3px 10px;
    border-radius: 99px;
    border: 1px solid;
    white-space: nowrap;
  }
  .gap.ok {
    color: var(--good);
    border-color: rgba(127, 191, 106, 0.4);
  }
  .gap.over {
    color: var(--warn);
    border-color: rgba(224, 168, 75, 0.4);
  }
  .gap.bad {
    color: var(--bad);
    border-color: rgba(217, 101, 75, 0.5);
    animation: pulse-glow 2s ease-in-out infinite;
  }
  .warn {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    color: var(--warn);
    border-color: rgba(224, 168, 75, 0.35);
  }
  .warn.soft {
    color: var(--text-dim);
    border-color: var(--line);
  }

  .acts {
    position: relative;
    display: grid;
    grid-template-columns: repeat(var(--n), 1fr);
    padding: 4px;
    border-radius: 10px;
    background: var(--bg-1);
    border: 1px solid var(--line);
    flex-shrink: 0;
  }
  .pill-bg {
    position: absolute;
    top: 4px;
    bottom: 4px;
    left: 4px;
    width: calc((100% - 8px) / var(--n));
    border-radius: 7px;
    background: linear-gradient(180deg, rgba(201, 166, 94, 0.22), rgba(201, 166, 94, 0.08));
    border: 1px solid rgba(201, 166, 94, 0.35);
    transition: transform 420ms var(--ease-spring);
  }
  .act {
    position: relative;
    border: none;
    background: none;
    padding: 8px 4px;
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 13px;
    letter-spacing: 0.06em;
    color: var(--text-faint);
    transition: color 200ms ease;
  }
  .act.reached {
    color: var(--text-dim);
  }
  .act.active {
    color: var(--gold-bright);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    flex: 1;
  }
  .act-rewards {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    font-size: 12px;
    padding: 2px 9px;
    border-radius: 99px;
    color: var(--gold-bright);
    background: rgba(201, 166, 94, 0.1);
    border: 1px solid rgba(201, 166, 94, 0.3);
  }

  .timeline {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    padding: 4px 8px 24px 4px;
    min-height: 0;
  }
  .timeline::before {
    content: "";
    position: absolute;
    left: 15px;
    top: 14px;
    bottom: 14px;
    width: 2px;
    background: linear-gradient(180deg, var(--gold-dim), var(--line) 70%);
  }
</style>
