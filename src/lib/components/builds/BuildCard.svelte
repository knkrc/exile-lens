<script lang="ts">
  import type { Snippet } from "svelte";
  import { fly } from "svelte/transition";
  import AscPortrait from "./AscPortrait.svelte";
  import SkillChips from "./SkillChips.svelte";

  interface Props {
    className: string;
    ascendancy: string;
    /** Yazarın verdiği ad; yoksa ya da ascendancy ile aynıysa gösterilmez */
    name: string;
    tagline?: string;
    level: number;
    skills: string[];
    index?: number;
    onclick: () => void;
    badge?: Snippet;
    footer?: Snippet;
  }
  let { className, ascendancy, name, tagline = "", level, skills, index = 0, onclick, badge, footer }: Props = $props();

  const asc = $derived(ascendancy || className);
  const named = $derived(!!name && name.toLowerCase() !== asc.toLowerCase());
  const facts = $derived([ascendancy && className, level > 1 && `Level ${level}`].filter(Boolean).join(" · "));
</script>

<button class="card entry" {onclick} in:fly={{ y: 8, duration: 240, delay: Math.min(index, 12) * 25 }}>
  <span class="head">
    <AscPortrait name={asc} />
    <span class="titles" lang="en">
      <span class="asc">{asc}</span>
      {#if named}<span class="name" title={name}>{name}</span>{/if}
      <span class="facts">{facts}</span>
    </span>
    {@render badge?.()}
  </span>
  {#if named && tagline}<span class="tag" lang="en" title={tagline}>{tagline}</span>{/if}
  <span class="foot">
    {#if skills.length}<SkillChips {skills} />{/if}
    {@render footer?.()}
  </span>
</button>

<style>
  .entry {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: left;
    cursor: pointer;
    color: inherit;
    font: inherit;
    min-width: 0;
    height: 100%;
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
  .head {
    display: flex;
    align-items: center;
    gap: 13px;
    min-width: 0;
  }
  .titles {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .asc {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 17px;
    line-height: 1.2;
    color: var(--gold-bright);
  }
  .name {
    font-weight: 600;
    font-size: 14px;
    line-height: 1.3;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .facts {
    font-size: 12px;
    color: var(--text-dim);
  }
  .tag {
    font-size: 12px;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .foot {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
</style>
