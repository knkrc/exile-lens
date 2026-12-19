<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Icon from "./Icon.svelte";
  import { t } from "$lib/i18n";

  let { gameActive = false }: { gameActive?: boolean } = $props();
  const win = getCurrentWindow();
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <span class="sigil" aria-hidden="true"></span>
    <span class="name" data-tauri-drag-region>{$t("app.name")}</span>
  </div>

  <div class={["status", { on: gameActive }]} data-tauri-drag-region>
    <span class="dot"></span>
    {gameActive ? $t("status.gameActive") : $t("status.gameInactive")}
  </div>

  <div class="controls">
    <button aria-label="minimize" onclick={() => win.minimize()}><Icon name="min" size={14} /></button>
    <button aria-label="maximize" onclick={() => win.toggleMaximize()}><Icon name="max" size={12} /></button>
    <button aria-label="close" class="close" onclick={() => win.close()}><Icon name="close" size={14} /></button>
  </div>
</header>

<style>
  .titlebar {
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: 14px;
    border-bottom: 1px solid var(--line);
    background: linear-gradient(180deg, rgba(34, 29, 24, 0.9), rgba(17, 15, 13, 0.9));
    flex-shrink: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .sigil {
    width: 16px;
    height: 16px;
    transform: rotate(45deg);
    border: 1.5px solid var(--gold);
    box-shadow: 0 0 10px rgba(201, 166, 94, 0.45);
    background: radial-gradient(circle, var(--gold-bright) 0 2px, transparent 3px);
  }
  .name {
    font-family: var(--font-display);
    font-weight: 700;
    letter-spacing: 0.14em;
    font-size: 13px;
    background: linear-gradient(180deg, var(--gold-bright), var(--gold));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-faint);
    transition: color 300ms ease;
  }
  .status .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-faint);
    transition:
      background 300ms ease,
      box-shadow 300ms ease;
  }
  .status.on {
    color: var(--good);
  }
  .status.on .dot {
    background: var(--good);
    box-shadow: 0 0 8px var(--good);
    animation: breathe 2.4s ease-in-out infinite;
  }
  @keyframes breathe {
    50% {
      box-shadow: 0 0 2px var(--good);
    }
  }
  .controls {
    display: flex;
    height: 100%;
  }
  .controls button {
    width: 46px;
    height: 100%;
    border: none;
    background: transparent;
    color: var(--text-dim);
    display: grid;
    place-items: center;
    transition:
      background 140ms ease,
      color 140ms ease;
  }
  .controls button:hover {
    background: rgba(255, 255, 255, 0.06);
    color: var(--text);
  }
  .controls button.close:hover {
    background: #b23a2a;
    color: #fff;
  }
</style>
