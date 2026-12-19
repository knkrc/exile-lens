<script lang="ts">
  import { onMount } from "svelte";
  import { scale } from "svelte/transition";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import PriceResult from "$lib/components/PriceResult.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { t, type Key } from "$lib/i18n";
  import { loadSettings, settings } from "$lib/stores";
  import { api, errorCode, type ParsedItem, type PriceCheckResult, type StatFilter } from "$lib/api";

  let text = "";
  let detailed = $state(false);
  let item = $state<ParsedItem | null>(null);
  let result = $state<PriceCheckResult | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  /** Her yeni kontrolde artar; açılış animasyonunu yeniden tetikler */
  let seq = $state(0);

  function msg(e: unknown) {
    const code = errorCode(e);
    const key = `err.${code}` as Key;
    return $t(key) !== key ? $t(key) : code;
  }

  async function run(filters: StatFilter[] | null = null) {
    loading = true;
    error = null;
    const mySeq = seq;
    try {
      const r = await api.priceCheck(text, { filters });
      if (mySeq === seq) result = r;
    } catch (e) {
      if (mySeq === seq) error = msg(e);
    } finally {
      if (mySeq === seq) loading = false;
    }
  }

  function close() {
    api.hideOverlay();
  }

  onMount(() => {
    document.documentElement.style.background = "transparent";
    loadSettings().catch(() => {});
    const unPrice = listen<{ text: string; detailed: boolean }>("price-check", async (e) => {
      seq++;
      text = e.payload.text;
      detailed = e.payload.detailed;
      result = null;
      error = null;
      try {
        item = await api.parseItem(text);
        run();
      } catch (err) {
        item = null;
        error = msg(err);
      }
    });
    const unBlur = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (!focused && $settings?.overlayHideOnBlur !== false) close();
    });
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      unPrice.then((f) => f());
      unBlur.then((f) => f());
      window.removeEventListener("keydown", onKey);
    };
  });
</script>

{#key seq}
  <div class="panel card ornate" in:scale={{ start: 0.94, duration: 220, opacity: 0 }}>
    <div class="bar" data-tauri-drag-region>
      <span class="title" data-tauri-drag-region>{$t("price.title")}</span>
      <button class="x" aria-label={$t("common.close")} onclick={close}><Icon name="close" size={14} /></button>
    </div>
    <div class="content">
      <PriceResult {item} {result} {loading} {error} compact showFilters={detailed} onsearch={(f) => run(f)} />
    </div>
  </div>
{/key}

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
  }
  .panel {
    position: absolute;
    inset: 6px;
    display: flex;
    flex-direction: column;
    background: rgba(14, 12, 10, 0.94);
    border-color: var(--line-strong);
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.6),
      0 12px 40px rgba(0, 0, 0, 0.6);
    overflow: hidden;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 8px 6px 14px;
    border-bottom: 1px solid var(--line);
    background: linear-gradient(180deg, rgba(40, 33, 26, 0.9), rgba(20, 17, 14, 0.9));
  }
  .title {
    font-family: var(--font-display);
    font-size: 12px;
    letter-spacing: 0.14em;
    color: var(--gold);
  }
  .x {
    border: none;
    background: transparent;
    color: var(--text-dim);
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 6px;
  }
  .x:hover {
    background: rgba(255, 255, 255, 0.08);
    color: var(--text);
  }
  .content {
    flex: 1;
    min-height: 0;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
  }
  .content > :global(.result) {
    flex: 1;
  }
</style>
