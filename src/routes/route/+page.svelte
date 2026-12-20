<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { onMount } from "svelte";
  import { fade, slide } from "svelte/transition";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { t, locale } from "$lib/i18n";
  import { api, type FollowInfo } from "$lib/api";
  import { listen } from "@tauri-apps/api/event";
  import { followHint } from "$lib/builds";
  import { loadSettings, settings } from "$lib/stores";
  import { campaign } from "$lib/campaign/store";
  import { zones, zoneIndex, loc, nextZones, levelGap } from "$lib/campaign/route";

  let collapsed = $state(false);
  let widget = $state<HTMLElement | null>(null);
  let head = $state<HTMLElement | null>(null);

  onMount(() => {
    document.documentElement.style.background = "transparent";
    loadSettings().catch(() => {});
    api.routeGetLayout().then((l) => (collapsed = l.collapsed)).catch(() => {});
    loadFollow();
    const un = listen("build-follow", loadFollow);
    return () => {
      un.then((f) => f());
      clearTimeout(remindTimer);
    };
  });

  // --- Takip edilen build: level atlayınca kısa hatırlatma ---
  const REMIND_MS = 25_000;
  let follow = $state<FollowInfo | null>(null);
  let remind = $state<{ level: number } | null>(null);
  let lastLevel: number | null = null;
  let lastName: string | null = null;
  let remindTimer = 0;

  function loadFollow() {
    api.followInfo().then((f) => (follow = f)).catch(() => {});
  }

  $effect(() => {
    const lvl = $campaign?.charLevel ?? null;
    const name = $campaign?.charName ?? null;
    if (lvl == null) return;
    if (lastLevel != null && lvl > lastLevel && follow && name === lastName) {
      remind = { level: lvl };
      clearTimeout(remindTimer);
      remindTimer = window.setTimeout(() => (remind = null), REMIND_MS);
    }
    lastLevel = lvl;
    lastName = name;
  });

  const hint = $derived(remind && follow ? followHint(follow.steps, remind.level) : null);

  const st = $derived($campaign);
  const idx = $derived(st?.areaId ? (zoneIndex.get(st.areaId) ?? -1) : -1);
  const zone = $derived(idx >= 0 ? zones[idx] : null);
  // Town'daysan sıradakiler ulaşılan en ileri zone'dan sonrası
  const from = $derived(
    zone?.town && st?.furthestId ? (zoneIndex.get(st.furthestId) ?? idx) : idx,
  );
  const upcoming = $derived(from >= 0 ? nextZones(from, 2) : []);
  const gap = $derived(levelGap(st?.charLevel ?? null, st?.areaLevel ?? null));
  const inCampaign = $derived(!!zone && zone.act <= 6);
  const visible = $derived(inCampaign || !!(remind && follow));

  /** Pencere boyunu içeriğe uydurur ve başlık çubuğunun yerini bildirir. */
  function report() {
    if (!widget || !head) {
      api.routeReport(1, null).catch(() => {});
      return;
    }
    const w = widget.getBoundingClientRect();
    const h = head.getBoundingClientRect();
    api.routeReport(w.bottom + 8, [h.left, h.top, h.width, h.height]).catch(() => {});
  }

  $effect(() => {
    void visible;
    if (!widget) {
      report();
      return;
    }
    const ro = new ResizeObserver(report);
    ro.observe(widget);
    report();
    return () => ro.disconnect();
  });

  function toggle() {
    collapsed = !collapsed;
    api.routeSetCollapsed(collapsed).catch(() => {});
  }

  function drag(e: MouseEvent) {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    getCurrentWindow().startDragging().catch(() => {});
  }

  const toggleKey = $derived($settings?.hotkeyRouteToggle ?? "Ctrl+Shift+R");
</script>

{#snippet reminder()}
  {#if remind && follow}
    <div class="remind" transition:slide={{ duration: 200 }}>
      <div class="rl" lang="en">{$t("route.followUp", { level: remind.level, name: follow.name })}</div>
      {#if hint}
        <div class="rs">
          {#if hint.step.level != null && hint.step.level < remind.level}
            {$t("route.followDone")}
          {:else}
            {$t("route.followStep", { step: hint.step.title, n: hint.step.added })}
          {/if}
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

{#if visible && !inCampaign}
  <div class="widget" bind:this={widget} in:fade={{ duration: 200 }}>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="head" bind:this={head} onmousedown={drag} title={$t("route.drag")}>
      <span class="grip" aria-hidden="true"></span>
      <span class="act"><Tx text={$t("route.build")} /></span>
      <span class="spacer"></span>
      <button class="ib" onclick={() => (remind = null)} title={$t("common.close")}>
        <Icon name="close" size={13} />
      </button>
    </div>
    {@render reminder()}
  </div>
{:else if visible && zone}
  <div class={["widget", { collapsed }]} bind:this={widget} in:fade={{ duration: 200 }}>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="head" bind:this={head} onmousedown={drag} title={$t("route.drag")}>
      <span class="grip" aria-hidden="true"></span>
      <span class="act">{$t("campaign.act", { n: zone.act })}</span>
      {#if collapsed}
        <span class="bar-zone" lang="en">{zone.name}</span>
      {:else if gap !== null && gap < -2}
        <span class="warn">{$t("campaign.underLevel", { n: -gap })}</span>
      {/if}
      <span class="spacer"></span>
      <button class="ib" onclick={toggle} title={collapsed ? $t("route.expand") : $t("route.collapse")}>
        <Icon name={collapsed ? "down" : "up"} size={13} />
      </button>
      <button class="ib" onclick={() => api.routeClose()} title={$t("route.close", { key: toggleKey })}>
        <Icon name="close" size={13} />
      </button>
    </div>

    {#if !collapsed}
      <div class="body" transition:slide={{ duration: 180 }}>
        {#key zone.id}
          <div class="inner" in:fade={{ duration: 220 }}>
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
      </div>
    {/if}
    {@render reminder()}
  </div>
{/if}

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    overflow: hidden;
  }
  .widget {
    margin: 6px;
    width: 328px;
    box-sizing: border-box;
    border-radius: 10px;
    background: rgba(10, 9, 8, 0.8);
    border: 1px solid rgba(201, 166, 94, 0.28);
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.5);
    text-shadow: 0 1px 2px #000;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 6px 5px 8px;
    cursor: grab;
    user-select: none;
    background: rgba(201, 166, 94, 0.07);
    border-bottom: 1px solid rgba(201, 166, 94, 0.16);
  }
  .collapsed .head {
    border-bottom-color: transparent;
  }
  .head:active {
    cursor: grabbing;
  }
  .grip {
    width: 6px;
    height: 12px;
    flex: none;
    opacity: 0.55;
    background-image: radial-gradient(circle, var(--gold) 1px, transparent 1.3px);
    background-size: 3px 4px;
  }
  .remind {
    padding: 8px 12px 9px;
    border-top: 1px solid rgba(59, 168, 106, 0.35);
    background: rgba(59, 168, 106, 0.1);
  }
  .rl {
    font-size: 12.5px;
    font-weight: 700;
    color: #8fe0b0;
  }
  .rs {
    margin-top: 2px;
    font-size: 12px;
    color: var(--text);
  }
  .act {
    flex: none;
    font-family: var(--font-display);
    font-size: 11px;
    letter-spacing: 0.16em;
    color: var(--gold);
  }
  .bar-zone {
    min-width: 0;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--gold-bright);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .warn {
    min-width: 0;
    font-size: 11px;
    color: var(--bad);
  }
  .spacer {
    flex: 1;
  }
  .ib {
    flex: none;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    transition:
      color 150ms ease,
      background 150ms ease;
  }
  .ib:hover {
    color: var(--gold-bright);
    background: rgba(201, 166, 94, 0.14);
    border-color: rgba(201, 166, 94, 0.3);
  }
  .body {
    overflow: hidden;
  }
  .inner {
    padding: 8px 12px 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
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
    line-height: 1.4;
    color: var(--text);
  }
  .chip {
    align-self: flex-start;
    max-width: 100%;
    box-sizing: border-box;
    font-size: 11px;
    line-height: 1.35;
    padding: 2px 8px;
    border-radius: 10px;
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
