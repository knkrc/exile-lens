<script lang="ts">
  import { fade } from "svelte/transition";
  import Tx from "$lib/components/Tx.svelte";
  import PopularBuilds from "$lib/components/builds/PopularBuilds.svelte";
  import DiscoverBuilds from "$lib/components/builds/DiscoverBuilds.svelte";
  import MyBuilds from "$lib/components/builds/MyBuilds.svelte";
  import { t } from "$lib/i18n";
  import { openBuildId } from "$lib/stores";

  type Sub = "discover" | "mine" | "popular";
  const SUBS: Sub[] = ["discover", "mine", "popular"];
  let sub = $state<Sub>((sessionStorage.getItem("builds-sub") as Sub) || "discover");
  $effect(() => {
    if ($openBuildId) sub = "mine";
  });
  $effect(() => sessionStorage.setItem("builds-sub", sub));
</script>

<div class="wrap">
  <nav class="subs">
    {#each SUBS as s}
      <button class={["st", { active: sub === s }]} onclick={() => (sub = s)}>
        <Tx text={$t(`builds.sub.${s}`)} />
        {#if sub === s}<span class="ul" in:fade={{ duration: 150 }}></span>{/if}
      </button>
    {/each}
  </nav>
  {#if sub === "discover"}
    <DiscoverBuilds />
  {:else if sub === "mine"}
    <MyBuilds />
  {:else}
    <PopularBuilds />
  {/if}
</div>

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 18px;
    min-height: 100%;
  }
  .subs {
    display: flex;
    gap: 4px;
    margin-top: -10px;
    border-bottom: 1px solid var(--line);
  }
  .st {
    position: relative;
    padding: 6px 16px 9px;
    background: none;
    border: 0;
    color: var(--text-dim);
    font-size: 13.5px;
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
</style>
