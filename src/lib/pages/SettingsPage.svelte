<script lang="ts">
  import Tx from "$lib/components/Tx.svelte";
  import { fly } from "svelte/transition";
  import { onMount } from "svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { t } from "$lib/i18n";
  import { settings, saveSettings } from "$lib/stores";
  import { api, type League, type Settings } from "$lib/api";

  let draft = $state<Settings | null>(null);
  let leagues = $state<League[]>([]);
  let hasSid = $state(false);
  let sid = $state("");
  let saved = $state(false);

  onMount(async () => {
    draft = $settings ? { ...$settings } : await api.getSettings();
    hasSid = await api.hasPoesessid().catch(() => false);
    leagues = await api.leagues().catch(() => []);
  });

  async function save() {
    if (!draft) return;
    await saveSettings({ ...draft });
    saved = true;
    setTimeout(() => (saved = false), 1600);
  }

  async function saveSid() {
    await api.setPoesessid(sid.trim() || null);
    sid = "";
    hasSid = await api.hasPoesessid();
  }

  async function clearSid() {
    await api.setPoesessid(null);
    hasSid = false;
  }
</script>

{#if draft}
  <section class="page">
    <header class="top" in:fly={{ y: -8, duration: 300 }}>
      <h1><Tx text={$t("settings.title")} /></h1>
      <button class="btn" onclick={save}>
        {#if saved}<Icon name="check" size={15} />{$t("common.saved")}{:else}{$t("common.save")}{/if}
      </button>
    </header>

    <div class="cols">
      <div class="card group" in:fly={{ y: 10, duration: 320 }}>
        <h2><Tx text={$t("settings.general")} /></h2>
        <label class="field">
          <span>{$t("settings.language")}</span>
          <select bind:value={draft.language}>
            <option value="tr">Türkçe</option>
            <option value="en">English</option>
          </select>
        </label>
        <label class="field">
          <span>{$t("settings.league")}</span>
          <select bind:value={draft.league}>
            <option value="">{$t("settings.leagueAuto")}</option>
            {#each leagues as l}<option value={l.id}>{l.text}</option>{/each}
          </select>
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={draft.onlineOnly} />{$t("settings.onlineOnly")}
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={draft.restoreClipboard} />{$t("settings.restoreClipboard")}
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={draft.overlayHideOnBlur} />{$t("settings.hideOnBlur")}
        </label>
      </div>

      <div class="card group" in:fly={{ y: 10, duration: 320, delay: 60 }}>
        <h2><Tx text={$t("settings.hotkeys")} /></h2>
        <label class="field">
          <span>{$t("settings.hotkeyQuick")}</span>
          <input bind:value={draft.hotkeyPriceQuick} />
        </label>
        <label class="field">
          <span>{$t("settings.hotkeyDetailed")}</span>
          <input bind:value={draft.hotkeyPriceDetailed} />
        </label>
        <label class="field">
          <span>{$t("settings.hotkeyRoute")}</span>
          <input bind:value={draft.hotkeyRouteToggle} />
        </label>
        <p class="hint">{$t("settings.hotkeyHint")}</p>

        <h2 class="mt"><Tx text={$t("settings.game")} /></h2>
        <label class="field">
          <span>{$t("settings.clientLog")}</span>
          <input bind:value={draft.clientLogPath} placeholder="…\steamapps\common\Path of Exile 2\logs\Client.txt" />
        </label>
        <p class="hint">{$t("settings.clientLogHint")}</p>
        <label class="check">
          <input type="checkbox" bind:checked={draft.routeWidget} />{$t("settings.routeWidget")}
        </label>
      </div>

      <div class="card group" in:fly={{ y: 10, duration: 320, delay: 120 }}>
        <h2><Tx text={$t("settings.account")} /></h2>
        <label class="field">
          <span>{$t("settings.accountName")}</span>
          <input bind:value={draft.accountName} placeholder="İsim#1234" autocomplete="off" spellcheck="false" />
        </label>
        <p class="hint">{$t("settings.accountNameHint")}</p>
        <div class={["sid-status", { ok: hasSid }]}>
          <Icon name="key" size={16} />
          {$t("settings.poesessid")}: {hasSid ? $t("settings.poesessidSet") : $t("settings.poesessidNotSet")}
          {#if hasSid}<button class="link" onclick={clearSid}>{$t("common.clear")}</button>{/if}
        </div>
        <div class="sid-row">
          <input type="password" bind:value={sid} placeholder="POESESSID" autocomplete="off" />
          <button class="btn" onclick={saveSid} disabled={!sid.trim()}>{$t("common.save")}</button>
        </div>
        <p class="hint">{$t("settings.poesessidHint")}</p>
      </div>
    </div>
  </section>
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h1 {
    font-size: 26px;
    color: var(--gold-bright);
  }
  h2 {
    font-size: 14px;
    color: var(--gold);
    margin-bottom: 4px;
  }
  h2.mt {
    margin-top: 14px;
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 16px;
  }
  .group {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 13px;
    color: var(--text-dim);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: 13px;
    color: var(--text-dim);
    cursor: pointer;
  }
  .check input {
    accent-color: var(--gold);
  }
  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--text-faint);
  }
  .sid-status {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--text-faint);
  }
  .sid-status.ok {
    color: var(--good);
  }
  .link {
    margin-left: auto;
    border: none;
    background: none;
    color: var(--text-dim);
    text-decoration: underline;
    font-size: 12px;
  }
  .sid-row {
    display: flex;
    gap: 8px;
  }
  .sid-row input {
    flex: 1;
  }
</style>
