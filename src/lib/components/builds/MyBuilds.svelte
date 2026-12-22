<script lang="ts">
  import { onMount } from "svelte";
  import { fly, fade, slide } from "svelte/transition";
  import Icon from "$lib/components/Icon.svelte";
  import Tx from "$lib/components/Tx.svelte";
  import BuildDetail from "./BuildDetail.svelte";
  import { t, locale } from "$lib/i18n";
  import { openBuildId } from "$lib/stores";
  import { api, errorCode, type BuildListing, type BuildSummary } from "$lib/api";

  let list = $state<BuildListing | null>(null);
  let openId = $state<string | null>(null);
  let error = $state<string | null>(null);

  // İçe aktarma
  let showImport = $state(false);
  let code = $state("");
  let name = $state("");
  let source = $state("");
  let preview = $state<BuildSummary | null>(null);
  let previewErr = $state<string | null>(null);
  let busy = $state(false);

  // Panoda bulunan kod
  let clip = $state<{ code: string; summary: BuildSummary } | null>(null);
  const dismissed = new Set<string>(JSON.parse(sessionStorage.getItem("pob-dismissed") ?? "[]"));
  const keyOf = (c: string) => c.slice(-48);

  async function load() {
    try {
      list = await api.libraryList();
    } catch (e) {
      error = errorCode(e);
    }
  }

  async function checkClipboard() {
    const r = await api.clipboardPob().catch(() => null);
    if (!r) return;
    const [c, summary, known] = r;
    if (known || dismissed.has(keyOf(c)) || c === code) return;
    clip = { code: c, summary };
  }

  onMount(() => {
    load();
    checkClipboard();
    const onFocus = () => checkClipboard();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  });

  // Başka yerden eklenen build'i aç
  $effect(() => {
    const id = $openBuildId;
    if (!id) return;
    clip = null;
    load().then(() => {
      openId = id;
      openBuildId.set(null);
    });
  });

  // Yapıştırılan kodun önizlemesi
  let timer = 0;
  $effect(() => {
    const c = code.trim();
    clearTimeout(timer);
    preview = null;
    previewErr = null;
    if (!c) return;
    timer = window.setTimeout(async () => {
      try {
        preview = await api.pobPreview(c);
      } catch (e) {
        if (c === code.trim()) previewErr = errorCode(e);
      }
    }, 250);
  });

  async function importCode(c: string, n = "", s = "") {
    busy = true;
    try {
      const id = await api.libraryAdd(c, n, s);
      code = name = source = "";
      showImport = false;
      clip = null;
      await load();
      openId = id;
    } catch (e) {
      previewErr = errorCode(e);
    } finally {
      busy = false;
    }
  }

  function dismissClip() {
    if (!clip) return;
    dismissed.add(keyOf(clip.code));
    sessionStorage.setItem("pob-dismissed", JSON.stringify([...dismissed].slice(-50)));
    clip = null;
  }

  const describe = (s: BuildSummary) =>
    [s.ascendancy || s.className, s.level > 1 && `Level ${s.level}`, s.mainSkill].filter(Boolean).join(" · ");

  const openEntry = $derived(list?.builds.find((b) => b.id === openId) ?? null);
  const dateFmt = $derived(new Intl.DateTimeFormat($locale === "tr" ? "tr-TR" : "en-GB", { dateStyle: "medium" }));
</script>

{#if openEntry}
  {#key openEntry.id}
    <BuildDetail
      entry={openEntry}
      following={list?.follow === openEntry.id}
      onback={() => (openId = null)}
      onchange={load}
    />
  {/key}
{:else}
  <div class="mine" in:fade={{ duration: 180 }}>
    <header class="top">
      <div>
        <h1><Tx text={$t("mybuilds.title")} /></h1>
        <p class="sub"><Tx text={$t("mybuilds.desc")} /></p>
      </div>
      <button class="btn" onclick={() => (showImport = !showImport)}>
        <Icon name={showImport ? "close" : "spark"} size={14} />
        {$t("mybuilds.import")}
      </button>
    </header>

    {#if clip}
      <div class="card clip" transition:slide={{ duration: 220 }}>
        <Icon name="spark" size={16} />
        <div class="clip-text">
          <b><Tx text={$t("mybuilds.clipFound")} /></b>
          <span lang="en">{describe(clip.summary)}</span>
          <span class="faint">{$t("mybuilds.steps", { n: clip.summary.specs })}</span>
        </div>
        <button class="btn" disabled={busy} onclick={() => clip && importCode(clip.code)}>{$t("mybuilds.importNow")}</button>
        <button class="btn ghost" onclick={dismissClip}>{$t("mybuilds.ignore")}</button>
      </div>
    {/if}

    {#if showImport}
      <div class="card import" transition:slide={{ duration: 220 }}>
        <label>
          <span class="label"><Tx text={$t("mybuilds.code")} /></span>
          <textarea bind:value={code} rows="3" spellcheck="false" placeholder={$t("mybuilds.codePh")}></textarea>
        </label>
        <div class="row">
          <label>
            <span class="label">{$t("mybuilds.name")}</span>
            <input bind:value={name} maxlength="80" placeholder={preview ? describe(preview) : ""} />
          </label>
          <label>
            <span class="label"><Tx text={$t("mybuilds.source")} /></span>
            <input bind:value={source} placeholder={$t("mybuilds.sourcePh")} />
          </label>
        </div>
        <div class="row end">
          <span class="pv">
            {#if preview}
              <span class="ok" in:fade><Icon name="check" size={13} /> <span lang="en">{describe(preview)}</span>
                · {$t("mybuilds.steps", { n: preview.specs })}</span>
            {:else if previewErr === "link"}
              <span class="bad"><Tx text={$t("mybuilds.errLink")} /></span>
            {:else if previewErr}
              <span class="bad"><Tx text={$t("mybuilds.errCode")} /></span>
            {:else}
              <span class="faint"><Tx text={$t("mybuilds.codeHint")} /></span>
            {/if}
          </span>
          <button class="btn" disabled={!preview || busy} onclick={() => importCode(code, name, source)}>
            {$t("mybuilds.save")}
          </button>
        </div>
      </div>
    {/if}

    {#if error}
      <div class="card bad">{$t("mybuilds.error")} <span class="faint">({error})</span></div>
    {/if}

    {#if list && list.builds.length === 0 && !showImport}
      <div class="card empty" in:fly={{ y: 8, duration: 260 }}>
        <Icon name="swords" size={28} />
        <p><Tx text={$t("mybuilds.empty")} /></p>
        <ol>
          <li><Tx text={$t("mybuilds.how1")} /></li>
          <li><Tx text={$t("mybuilds.how2")} /></li>
          <li><Tx text={$t("mybuilds.how3")} /></li>
        </ol>
      </div>
    {:else if list}
      <div class="grid">
        {#each list.builds as b, i (b.id)}
          <button class="card ornate entry" onclick={() => (openId = b.id)} in:fly={{ y: 8, duration: 240, delay: i * 30 }}>
            <div class="eh">
              <span class="en" lang="en">{b.name}</span>
              {#if list.follow === b.id}<span class="badge">{$t("mybuilds.following")}</span>{/if}
            </div>
            <span class="ed" lang="en">{describe(b.summary)}</span>
            <span class="meta">
              <span>{$t("mybuilds.steps", { n: b.summary.specs })}</span>
              {#if b.summary.items}<span>{$t("mybuilds.itemsN", { n: b.summary.items })}</span>{/if}
              {#if b.summary.hasNotes}<span>{$t("mybuilds.hasNotes")}</span>{/if}
              <span class="faint">{dateFmt.format(new Date(b.added * 1000))}</span>
            </span>
            {#if b.source}
              <span class="src faint">{new URL(b.source).hostname.replace(/^www\./, "")}</span>
            {/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .mine {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
  }
  .top .btn {
    flex: none;
    white-space: nowrap;
  }
  .sub {
    margin: 4px 0 0;
    color: var(--text-dim);
    font-size: 13px;
  }
  .clip {
    padding: 12px 16px;
    display: flex;
    align-items: center;
    gap: 12px;
    border-color: rgba(59, 168, 106, 0.5);
    color: #6fd39a;
  }
  .clip-text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--text);
    font-size: 13px;
    min-width: 0;
  }
  .clip-text b {
    color: #6fd39a;
  }
  .import {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .import label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex: 1;
  }
  textarea {
    resize: vertical;
    font-family: ui-monospace, Consolas, monospace;
    font-size: 11.5px;
    word-break: break-all;
  }
  .row {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
  .row.end {
    align-items: center;
    justify-content: space-between;
  }
  .pv {
    font-size: 12.5px;
    flex: 1;
    min-width: 0;
  }
  .ok {
    color: #6fd39a;
  }
  .bad {
    color: var(--bad);
  }
  .card.bad {
    padding: 12px 16px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 36px 24px;
    color: var(--text-dim);
  }
  .empty p {
    margin: 0;
    color: var(--text);
  }
  .empty ol {
    text-align: left;
    margin: 4px 0 0;
    padding-left: 20px;
    font-size: 13px;
    line-height: 1.8;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 12px;
  }
  .entry {
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    text-align: left;
    cursor: pointer;
    color: inherit;
    font: inherit;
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
  .eh {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
  }
  .en {
    flex: 1;
    min-width: 0;
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--gold-bright);
    font-size: 15px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .badge {
    flex: none;
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 7px;
    border-radius: 999px;
    background: #3ba86a;
    color: #08130c;
  }
  .ed {
    color: var(--text);
    font-size: 13px;
  }
  .meta {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 12px;
    color: var(--text-dim);
  }
  .src {
    font-size: 11.5px;
  }
</style>
