<script lang="ts">
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { listen } from "@tauri-apps/api/event";
  import TitleBar from "$lib/components/TitleBar.svelte";
  import Sidebar from "$lib/components/Sidebar.svelte";
  import CharacterPage from "$lib/pages/CharacterPage.svelte";
  import SettingsPage from "$lib/pages/SettingsPage.svelte";
  import CampaignPage from "$lib/pages/CampaignPage.svelte";
  import BuildsPage from "$lib/pages/BuildsPage.svelte";
  import StashPage from "$lib/pages/StashPage.svelte";
  import MarketPage from "$lib/pages/MarketPage.svelte";
  import { loadSettings } from "$lib/stores";
  import { api } from "$lib/api";
  import { openBuildId } from "$lib/stores";
  import type { Tab } from "$lib/types";

  let tab = $state<Tab>("character");
  let gameActive = $state(false);

  onMount(() => {
    loadSettings().catch(console.error);
    api.gameFocused().then((v) => (gameActive = v)).catch(() => {});
    const un = listen<boolean>("game-focus", (e) => (gameActive = e.payload));
    // Guide penceresinde kopyalanan/indirilen build kütüphaneye eklendi
    const imported = listen<string>("build-imported", (e) => {
      openBuildId.set(e.payload);
      tab = "builds";
    });
    return () => {
      un.then((f) => f());
      imported.then((f) => f());
    };
  });
</script>

<div class="app">
  <div class="ambient" aria-hidden="true"></div>
  <TitleBar {gameActive} />
  <div class="body">
    <Sidebar bind:active={tab} />
    <main>
      {#key tab}
        <div class="view" in:fly={{ y: 14, duration: 340, delay: 90 }} out:fade={{ duration: 90 }}>
          {#if tab === "character"}
            <CharacterPage />
          {:else if tab === "market"}
            <MarketPage />
          {:else if tab === "stash"}
            <StashPage />
          {:else if tab === "builds"}
            <BuildsPage />
          {:else if tab === "campaign"}
            <CampaignPage />
          {:else}
            <SettingsPage />
          {/if}
        </div>
      {/key}
    </main>
  </div>
</div>

<style>
  .app {
    position: relative;
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--bg-0);
    overflow: hidden;
  }
  .ambient {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background:
      radial-gradient(900px 500px at 85% -10%, rgba(201, 166, 94, 0.09), transparent 60%),
      radial-gradient(700px 500px at -10% 110%, rgba(140, 60, 30, 0.1), transparent 60%),
      url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='2' stitchTiles='stitch'/><feColorMatrix values='0 0 0 0 0.6 0 0 0 0 0.5 0 0 0 0 0.4 0 0 0 0.05 0'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>");
  }
  .body {
    position: relative;
    flex: 1;
    display: flex;
    min-height: 0;
  }
  main {
    position: relative;
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .view {
    grid-area: 1 / 1;
    padding: 24px 28px;
    overflow-y: auto;
    min-height: 0;
  }
</style>
