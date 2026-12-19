<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { t, locale } from "$lib/i18n";
  import { loadSettings } from "$lib/stores";
  import { campaign } from "$lib/campaign/store";
  import { zones, zoneIndex, loc, nextZones, levelGap } from "$lib/campaign/route";

  onMount(() => {
    document.documentElement.style.background = "transparent";
    loadSettings().catch(() => {});
  });

  const st = $derived($campaign);
  const idx = $derived(st?.areaId ? (zoneIndex.get(st.areaId) ?? -1) : -1);
  const zone = $derived(idx >= 0 ? zones[idx] : null);
  // Kasabadaysan sıradakiler ulaşılan en ileri bölgeden sonrası
  const from = $derived(
    zone?.town && st?.furthestId ? (zoneIndex.get(st.furthestId) ?? idx) : idx,
  );
  const upcoming = $derived(from >= 0 ? nextZones(from, 2) : []);
  const gap = $derived(levelGap(st?.charLevel ?? null, st?.areaLevel ?? null));
</script>

{#if zone && zone.act <= 6}
  {#key zone.id}
    <div class="widget" in:fly={{ x: -14, duration: 320 }} out:fade={{ duration: 120 }}>
      <div class="head">
        <span class="act">{$t("campaign.act", { n: zone.act })}</span>
        {#if gap !== null && gap < -2}
          <span class="warn">{$t("campaign.underLevel", { n: -gap })}</span>
        {/if}
      </div>
      <div class="zone" lang="en">{zone.name}</div>
      {#if loc(zone.objective, $locale)}
        <p class="obj">{loc(zone.objective, $locale)}</p>
      {/if}
      {#each loc(zone.rewards, $locale) as r}<span class="chip">{r}</span>{/each}

      {#if upcoming.length}
        <div class="next">
          <span class="label"><Tx text={$t("campaign.next")} /></span>
          {#each upcoming as z}
            <div class="nz">
              <span class="nzn" lang="en">{z.name}</span>
              {#if loc(z.objective, $locale)}<span class="nzo">{loc(z.objective, $locale)}</span>{/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/key}
{/if}

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
  }
  .widget {
    margin: 6px;
    padding: 10px 12px;
    border-radius: 10px;
    background: rgba(10, 9, 8, 0.78);
    border: 1px solid rgba(201, 166, 94, 0.28);
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.5);
    display: flex;
    flex-direction: column;
    gap: 5px;
    max-width: 320px;
    text-shadow: 0 1px 2px #000;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .act {
    font-family: var(--font-display);
    font-size: 11px;
    letter-spacing: 0.16em;
    color: var(--gold);
  }
  .warn {
    font-size: 11px;
    color: var(--bad);
  }
  .zone {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 15px;
    color: var(--gold-bright);
  }
  .obj {
    margin: 0;
    font-size: 12.5px;
    color: var(--text);
  }
  .chip {
    align-self: flex-start;
    font-size: 11px;
    padding: 1px 8px;
    border-radius: 99px;
    color: var(--gold-bright);
    background: rgba(201, 166, 94, 0.14);
    border: 1px solid rgba(201, 166, 94, 0.35);
  }
  .next {
    margin-top: 4px;
    padding-top: 6px;
    border-top: 1px solid rgba(201, 166, 94, 0.18);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .nz {
    display: flex;
    flex-direction: column;
    line-height: 1.3;
  }
  .nzn {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text);
  }
  .nzo {
    font-size: 11.5px;
    color: var(--text-dim);
  }
</style>
