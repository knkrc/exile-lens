<script lang="ts">
  import { fly } from "svelte/transition";
  import MarketView from "$lib/components/MarketView.svelte";
  import Tx from "$lib/components/Tx.svelte";
  import { t } from "$lib/i18n";
</script>

<section class="page">
  <header in:fly={{ y: -8, duration: 300 }}>
    <h1><Tx text={$t("market.title")} /></h1>
    <p class="sub">{$t("market.desc")}</p>
  </header>
  <MarketView />
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100%;
    min-height: 0;
  }
  h1 {
    font-size: 26px;
    color: var(--gold-bright);
  }
  .sub {
    margin: 4px 0 0;
    color: var(--text-dim);
  }
</style>
