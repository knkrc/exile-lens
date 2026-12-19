<script lang="ts">
  import { fly, slide } from "svelte/transition";
  import Icon from "./Icon.svelte";
  import { t, locale } from "$lib/i18n";
  import { loc, type Zone } from "$lib/campaign/route";

  let {
    zone: z,
    status: s,
    index: i,
    open,
    ontoggle,
  }: {
    zone: Zone;
    status: "done" | "current" | "next";
    index: number;
    open: boolean;
    ontoggle: () => void;
  } = $props();

  const objective = $derived(loc(z.objective, $locale));
  const rewards = $derived(loc(z.rewards, $locale));
  const tips = $derived(loc(z.tips, $locale));
</script>

<button
  class={["zone", s, { town: z.town, optional: z.optional }]}
  in:fly={{ y: 8, duration: 260, delay: Math.min(i, 14) * 22 }}
  onclick={ontoggle}
>
  <span class="node">
    {#if s === "done"}<Icon name="check" size={12} />{/if}
  </span>
  <div class="zbody">
    <div class="zhead">
      <span class="zn" lang="en">{z.name}</span>
      <span class="tags">
        {#if z.town}<span class="tag">{$t("campaign.town")}</span>{/if}
        {#if z.optional}<span class="tag opt">{$t("campaign.optional")}</span>{/if}
        {#if !z.town}<span class="alvl" title={$t("campaign.areaLevel")}>{z.level}</span>{/if}
      </span>
    </div>
    {#if objective}
      <p class="obj">{objective}</p>
    {/if}
    {#if rewards.length}
      <div class="chips">
        {#each rewards as r}<span class="chip">{r}</span>{/each}
      </div>
    {/if}
    {#if open && (tips.length || (!objective && !z.town) || z.confidence === "low")}
      <div class="more" transition:slide={{ duration: 200 }}>
        {#each tips as tip}
          <p class="tip"><Icon name="spark" size={13} />{tip}</p>
        {/each}
        {#if !objective && !z.town}
          <p class="faint">{$t("campaign.noGuide")}</p>
        {:else if z.confidence === "low" && objective}
          <p class="faint">{$t("campaign.unverified")}</p>
        {/if}
      </div>
    {/if}
  </div>
</button>

<style>
  .zone {
    position: relative;
    display: flex;
    gap: 14px;
    text-align: left;
    border: 1px solid transparent;
    background: transparent;
    border-radius: var(--radius);
    padding: 10px 12px 10px 4px;
    transition:
      background 200ms ease,
      border-color 200ms ease,
      opacity 200ms ease;
  }
  .zone:hover {
    background: rgba(255, 255, 255, 0.025);
  }
  .zone.done {
    opacity: 0.55;
  }
  .zone.done:hover {
    opacity: 0.85;
  }
  .zone.current {
    background: linear-gradient(90deg, rgba(201, 166, 94, 0.13), rgba(24, 21, 18, 0.6));
    border-color: rgba(201, 166, 94, 0.35);
    opacity: 1;
  }
  .node {
    position: relative;
    z-index: 1;
    flex-shrink: 0;
    width: 24px;
    height: 24px;
    margin-top: 1px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--bg-0);
    border: 2px solid var(--line-strong);
    color: var(--bg-0);
    transition: all 300ms var(--ease-out);
  }
  .zone.done .node {
    background: var(--gold-dim);
    border-color: var(--gold-dim);
  }
  .zone.current .node {
    background: var(--gold-bright);
    border-color: var(--gold-bright);
    box-shadow: 0 0 0 4px rgba(240, 210, 140, 0.18), 0 0 16px var(--gold);
    animation: beacon 2.2s ease-in-out infinite;
  }
  .zone.town .node {
    border-radius: 6px;
    transform: rotate(45deg) scale(0.8);
  }
  @keyframes beacon {
    50% {
      box-shadow: 0 0 0 8px rgba(240, 210, 140, 0.05), 0 0 22px var(--gold);
    }
  }
  .zbody {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .zhead {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .zn {
    font-weight: 600;
    font-size: 14px;
  }
  .zone.current .zn {
    color: var(--gold-bright);
    font-family: var(--font-display);
    font-size: 15px;
  }
  .tags {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .tag {
    font-size: 11px;
    color: var(--text-faint);
    border: 1px solid var(--line-strong);
    border-radius: 4px;
    padding: 0 6px;
  }
  .tag.opt {
    color: var(--mod-implicit);
    border-color: rgba(143, 143, 255, 0.35);
  }
  .alvl {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-dim);
    min-width: 26px;
    text-align: right;
  }
  .obj {
    margin: 0;
    color: var(--text-dim);
    font-size: 13px;
  }
  .zone.current .obj {
    color: var(--text);
  }
  .more {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .tip {
    display: flex;
    gap: 7px;
    align-items: flex-start;
    margin: 0;
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .tip :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
    color: var(--gold);
  }
  .faint {
    margin: 0;
    font-size: 12px;
    color: var(--text-faint);
    font-style: italic;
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
</style>
