<script lang="ts">
  import Icon from "./Icon.svelte";
  import { t, type Key } from "$lib/i18n";

  import type { Tab } from "$lib/types";
  let { active = $bindable<Tab>("character") }: { active?: Tab } = $props();

  const items: { id: Tab; icon: any; label: Key; soon?: boolean }[] = [
    { id: "character", icon: "user", label: "nav.character" },
    { id: "market", icon: "exchange", label: "nav.market" },
    { id: "stash", icon: "chest", label: "nav.stash" },
    { id: "builds", icon: "swords", label: "nav.builds" },
    { id: "campaign", icon: "map", label: "nav.campaign" },
  ];

  const ITEM_H = 48;
  const index = $derived(
    active === "settings" ? -1 : items.findIndex((i) => i.id === active),
  );
</script>

<nav class="sidebar">
  <div class="list">
    {#if index >= 0}
      <span class="indicator" style="transform: translateY({index * ITEM_H}px)"></span>
    {/if}
    {#each items as item (item.id)}
      <button
        class={["item", { active: active === item.id }]}
        style="height: {ITEM_H}px"
        onclick={() => (active = item.id)}
      >
        <Icon name={item.icon} size={19} />
        <span class="text">{$t(item.label)}</span>
        {#if item.soon}<span class="soon" title={$t("common.soon")}></span>{/if}
      </button>
    {/each}
  </div>

  <button
    class={["item settings", { active: active === "settings" }]}
    style="height: {ITEM_H}px"
    onclick={() => (active = "settings")}
  >
    <span class="gear"><Icon name="gear" size={19} /></span>
    <span class="text">{$t("nav.settings")}</span>
  </button>
</nav>

<style>
  .sidebar {
    width: 196px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 14px 10px;
    border-right: 1px solid var(--line);
    background: linear-gradient(180deg, rgba(20, 17, 14, 0.85), rgba(12, 11, 9, 0.85));
  }
  .list {
    position: relative;
    display: flex;
    flex-direction: column;
  }
  .indicator {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 48px;
    border-radius: 8px;
    background: linear-gradient(90deg, rgba(201, 166, 94, 0.16), rgba(201, 166, 94, 0.02));
    border: 1px solid rgba(201, 166, 94, 0.25);
    transition: transform 380ms var(--ease-spring);
    pointer-events: none;
  }
  .indicator::before {
    content: "";
    position: absolute;
    left: -1px;
    top: 10px;
    bottom: 10px;
    width: 3px;
    border-radius: 3px;
    background: var(--gold-bright);
    box-shadow: 0 0 10px var(--gold);
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 14px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-dim);
    font-size: 14px;
    font-weight: 500;
    text-align: left;
    transition:
      color 200ms ease,
      background 200ms ease;
  }
  .item:hover {
    color: var(--text);
  }
  .item.active {
    color: var(--gold-bright);
  }
  .item :global(svg) {
    transition: transform 300ms var(--ease-spring);
  }
  .item:hover :global(svg) {
    transform: scale(1.1);
  }
  .soon {
    margin-left: auto;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--gold-dim);
  }
  .settings.active {
    background: rgba(201, 166, 94, 0.1);
  }
  .gear {
    display: grid;
    transition: transform 600ms var(--ease-out);
  }
  .settings:hover .gear {
    transform: rotate(90deg);
  }
</style>
