<script lang="ts">
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import Icon from "$lib/components/Icon.svelte";
  import Tx from "$lib/components/Tx.svelte";
  import AscPortrait from "./AscPortrait.svelte";
  import PassiveTreeView from "./PassiveTreeView.svelte";
  import { t } from "$lib/i18n";
  import { openBuildId, settings } from "$lib/stores";
  import { campaign } from "$lib/campaign/store";
  import { api, artUrl, errorCode, type BuildEntry, type GemArt, type PassiveTree, type PobBuild, type PobGem } from "$lib/api";
  import { stepForLevel, pobColorRuns, slotRank, itemTradeUrl, rarityVar } from "$lib/builds";

  interface Props {
    entry: BuildEntry;
    following: boolean;
    /** Keşfet'ten açıldı: kütüphanede değil, yalnız görüntüleniyor */
    remote?: boolean;
    onback: () => void;
    onchange: () => void;
  }
  let { entry, following, remote = false, onback, onchange }: Props = $props();

  type Sub = "tree" | "gems" | "items" | "notes";
  let sub = $state<Sub>("tree");
  let build = $state<PobBuild | null>(null);
  let tree = $state<PassiveTree | null>(null);
  let error = $state<string | null>(null);
  let treeError = $state<string | null>(null);
  let step = $state(0);
  let manualStep = $state(false);
  let skillSet = $state(0);
  // Gem ikonları ve renkleri (RePoE); yüklenene kadar boş soket
  let gemArts = $state.raw(new Map<string, GemArt | null>());
  const gemKey = (g: PobGem) => `${g.skillId}|${g.gemId}|${g.name}`;
  const GEM_COLOR: Record<string, string> = { r: "#d24a3c", g: "#7dbb45", b: "#4d82e4", w: "#d8d2c4" };
  const gemColor = (g: PobGem) => GEM_COLOR[gemArts.get(gemKey(g))?.color ?? ""] ?? "var(--line-strong)";
  const gemFile = (g: PobGem) => gemArts.get(gemKey(g))?.file ?? null;
  $effect(() => {
    if (!build) return;
    const keys = new Map<string, PobGem>();
    for (const set of build.skillSets) for (const g of set.groups) for (const gem of g.gems) keys.set(gemKey(gem), gem);
    const list = [...keys.values()];
    if (!list.length) return;
    let alive = true;
    api
      .gemArt(list.map((g) => ({ skillId: g.skillId ?? "", gemId: g.gemId ?? "", name: g.name })))
      .then((arts) => {
        if (!alive) return;
        const m = new Map<string, GemArt | null>();
        list.forEach((g, i) => m.set(gemKey(g), arts[i] ?? null));
        gemArts = m;
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  });
  let itemSet = $state(0);
  let editing = $state(false);
  let draftName = $state("");
  let draftSource = $state("");
  let league = $state("");

  onMount(async () => {
    try {
      const b = await (remote ? api.discoverGet(entry.id) : api.libraryGet(entry.id));
      build = b;
      step = b.activeSpec;
      skillSet = b.activeSkillSet;
      itemSet = b.activeItemSet;
      api
        .passiveTree(b.specs[b.activeSpec]?.treeVersion)
        .then((tr) => (tree = tr))
        .catch((e) => (treeError = errorCode(e)));
    } catch (e) {
      error = errorCode(e);
    }
    const ls = await api.leagues().catch(() => []);
    league = $settings?.league || ls[0]?.id || "";
  });

  const charLevel = $derived($campaign?.charLevel ?? null);
  const followStep = $derived(build ? stepForLevel(build.specs, charLevel) : null);

  // Takipteyken (kullanıcı başka adım seçmediyse) level'a uyan adım
  $effect(() => {
    if (following && !manualStep && followStep != null) {
      step = followStep;
      pickStage(build!.specs[followStep].title);
    }
  });

  const spec = $derived(build?.specs[step] ?? null);
  const prevSpec = $derived(build && step > 0 ? build.specs[step - 1] : null);
  const addedCount = $derived.by(() => {
    if (!spec || !prevSpec) return 0;
    const p = new Set(prevSpec.nodes);
    return spec.nodes.filter((n) => !p.has(n)).length;
  });

  const items = $derived.by(() => {
    if (!build) return [];
    const set = build.itemSets[itemSet];
    const byId = new Map(build.items.map((i) => [i.id, i]));
    const rows = (set?.slots ?? [])
      .map(([slot, id]) => ({ slot, item: byId.get(id) }))
      .filter((r) => r.item);
    return rows.sort((a, b) => slotRank(a.slot) - slotRank(b.slot));
  });

  const statLine = $derived.by(() => {
    if (!build) return [];
    const want = [
      ["Life", "stat.life"],
      ["EnergyShield", "stat.es"],
      ["Mana", "stat.mana"],
      ["Spirit", "stat.spirit"],
      ["TotalDPS", "stat.dps"],
      ["CombinedDPS", "stat.dps"],
    ] as const;
    const out: { label: (typeof want)[number][1]; value: number }[] = [];
    const seen = new Set<string>();
    for (const [k, label] of want) {
      const v = build.stats.find(([s]) => s === k)?.[1];
      if (v && v > 0 && !seen.has(label)) {
        out.push({ label, value: v });
        seen.add(label);
      }
    }
    return out;
  });

  function fmt(v: number): string {
    if (v >= 1e6) return `${(v / 1e6).toFixed(1)}M`;
    if (v >= 1e4) return `${(v / 1e3).toFixed(0)}K`;
    return Math.round(v).toLocaleString();
  }

  // Guide'larda tree, gem ve item set'leri aynı adı taşır ("Levels 15 to 27"):
  // birini seçince diğerleri de o aşamaya geçer
  function pickStage(title: string) {
    if (!build || !title) return;
    // "Campaign · Level 1-30" adımı "Campaign" gem ve item set'ine karşılık gelir
    const stage = (t: string) => t.split(" · ")[0];
    const at = (l: { title: string }[]) => {
      const i = l.findIndex((s) => s.title === title);
      return i >= 0 ? i : l.findIndex((s) => s.title && stage(s.title) === stage(title));
    };
    const [a, b, c] = [at(build.specs), at(build.skillSets), at(build.itemSets)];
    if (a >= 0) step = a;
    if (b >= 0) skillSet = b;
    if (c >= 0) itemSet = c;
  }

  let saving = $state(false);
  async function saveToLibrary() {
    saving = true;
    try {
      openBuildId.set(await api.discoverSave(entry.id));
    } catch (e) {
      error = errorCode(e);
    } finally {
      saving = false;
    }
  }

  async function toggleFollow() {
    try {
      await api.libraryFollow(following ? null : entry.id);
      manualStep = false;
      onchange();
    } catch (e) {
      error = errorCode(e);
    }
  }

  function startEdit() {
    draftName = entry.name;
    draftSource = entry.source;
    editing = true;
  }

  async function saveEdit() {
    try {
      await api.libraryUpdate(entry.id, draftName, draftSource);
      editing = false;
      onchange();
    } catch (e) {
      error = errorCode(e);
    }
  }

  async function remove() {
    if (!confirm($t("mybuilds.confirmDelete", { name: entry.name }))) return;
    await api.libraryDelete(entry.id).catch(() => {});
    onchange();
    onback();
  }

  function openGuide() {
    if (entry.source) api.openGuide(entry.source, false, true).catch((e) => (error = errorCode(e)));
  }

  function tradeSearch(url: string | null) {
    if (url) api.openGuide(url, true).catch((e) => (error = errorCode(e)));
  }

  const asc = $derived(entry.summary.ascendancy || entry.summary.className);
  // Adsız build'in adı ascendancy'dir; ikinci kez yazma
  const named = $derived(entry.name.toLowerCase() !== asc.toLowerCase());
  const facts = $derived(
    [
      entry.name === entry.summary.title && entry.summary.tagline,
      entry.summary.ascendancy && entry.summary.className,
      entry.summary.level > 1 && `Level ${entry.summary.level}`,
    ]
      .filter(Boolean)
      .join(" · "),
  );

  const SUBS: Sub[] = ["tree", "gems", "items", "notes"];
</script>

<div class="detail" in:fly={{ x: 16, duration: 260 }}>
  <header class="top">
    <button class="btn ghost back" onclick={onback}>
      <span class="flip"><Icon name="up" size={14} /></span>
      {remote ? $t("discover.title") : $t("mybuilds.back")}
    </button>
    {#if editing}
      <div class="edit" in:fade={{ duration: 150 }}>
        <input bind:value={draftName} maxlength="80" placeholder={$t("mybuilds.name")} />
        <input bind:value={draftSource} placeholder={$t("mybuilds.sourcePh")} />
        <button class="btn" onclick={saveEdit}>{$t("common.save")}</button>
        <button class="btn ghost" onclick={() => (editing = false)}>{$t("common.cancel")}</button>
      </div>
    {:else}
      <div class="title" lang="en">
        <AscPortrait name={asc} size={64} />
        <div>
          <h1>{asc}</h1>
          {#if named}<p class="bname">{entry.name}</p>{/if}
          <p class="sub">{facts}</p>
        </div>
      </div>
      <div class="actions">
        {#if remote}
          <button class="btn" onclick={saveToLibrary} disabled={saving || !build}>
            <Icon name="spark" size={14} />
            <span><Tx text={$t("discover.save")} /></span>
          </button>
        {:else}
        <button class={["btn", following ? "" : "ghost", { on: following }]} onclick={toggleFollow}>
          <Icon name={following ? "check" : "spark"} size={14} />
          {following ? $t("mybuilds.following") : $t("mybuilds.follow")}
        </button>
        {/if}
        {#if entry.source}
          <button class="btn ghost" onclick={openGuide} title={entry.source}>
            <Icon name="external" size={14} />
            <span><Tx text={$t(remote ? "discover.openSource" : "mybuilds.openGuide")} /></span>
          </button>
        {/if}
        {#if !remote}
        <button class="btn ghost icon" onclick={startEdit} title={$t("mybuilds.edit")}><Icon name="gear" size={14} /></button>
        <button class="btn ghost icon danger" onclick={remove} title={$t("mybuilds.delete")}><Icon name="close" size={14} /></button>
        {/if}
      </div>
    {/if}
  </header>

  {#if error}
    <div class="card err">{$t("mybuilds.error")} <span class="faint">({error})</span></div>
  {/if}

  {#if build}
    {#if statLine.length}
      <div class="stats">
        {#each statLine as s}
          <div><b>{fmt(s.value)}</b><span lang="en">{$t(s.label)}</span></div>
        {/each}
      </div>
    {/if}

    <nav class="subs">
      {#each SUBS as s}
        <button class={["st", { active: sub === s }]} onclick={() => (sub = s)}>
          <Tx text={$t(`mybuilds.sub.${s}`)} />
          {#if sub === s}<span class="ul" in:fade={{ duration: 150 }}></span>{/if}
        </button>
      {/each}
    </nav>

    {#if sub === "tree"}
      <div class="tree-wrap" in:fade={{ duration: 180 }}>
        {#if build.specs.length > 1}
          <div class="steps">
            {#each build.specs as s, i}
              <button
                class={["step", { active: i === step, target: following && i === followStep }]}
                onclick={() => {
                  step = i;
                  manualStep = true;
                  pickStage(s.title);
                }}
                title={`${s.nodes.length} ${$t("tree.points")}`}
              >
                <span lang="en">{s.title}</span>
                {#if following && i === followStep}<span class="you">{$t("tree.you")}</span>{/if}
              </button>
            {/each}
          </div>
        {/if}
        <div class="tree-info">
          {#if spec}
            <span><b>{spec.nodes.length}</b> {$t("tree.points")}</span>
            {#if prevSpec}
              <span class="legend"><i class="sw added"></i>{$t("tree.added", { n: addedCount })}</span>
            {/if}
            <span class="legend"><i class="sw alloc"></i>{$t("tree.allocated")}</span>
          {/if}
          {#if following && charLevel != null}
            <span class="faint follow-note">
              {#if followStep != null}
                {$t("tree.followNote", { level: charLevel, step: build.specs[followStep].title })}
              {:else}
                {$t("tree.followNoLevels")}
              {/if}
            </span>
          {/if}
        </div>
        <div class="canvas card">
          {#if tree && spec}
            <PassiveTreeView
              {tree}
              className={build.className}
              ascendancy={build.ascendancy}
              nodes={spec.nodes}
              prev={prevSpec?.nodes ?? null}
              attrs={spec.attrs}
            />
          {:else if treeError}
            <p class="msg bad">{$t("tree.error")} <span class="faint">({treeError})</span></p>
          {:else}
            <div class="loading"><span class="spin on"><Icon name="refresh" size={18} /></span>{$t("tree.loading")}</div>
          {/if}
        </div>
        <p class="credit faint"><Tx text={$t("tree.credit")} /></p>
      </div>
    {:else if sub === "gems"}
      <div class="pane" in:fade={{ duration: 180 }}>
        {#if build.skillSets.length > 1}
          <div class="steps">
            {#each build.skillSets as s, i}
              <button class={["step", { active: i === skillSet }]} onclick={() => {
                  skillSet = i;
                  manualStep = true;
                  pickStage(s.title);
                }}>
                <span lang="en">{s.title || `Set ${i + 1}`}</span>
              </button>
            {/each}
          </div>
        {/if}
        <div class="gem-grid">
          {#each build.skillSets[skillSet]?.groups ?? [] as g, gi}
            {#if g.gems.length}
              <div class={["card gem-card", { off: !g.enabled }]} in:fly={{ y: 6, duration: 220, delay: gi * 25 }}>
                {#if g.label || g.slot}
                  <span class="label" lang="en">{g.label || g.slot}</span>
                {/if}
                {#each g.gems as gem}
                  <div
                    class={["gem", { support: gem.support, off: !gem.enabled }]}
                    style="--gc: {gemColor(gem)}"
                  >
                    <span class="sock">
                      {#if gemFile(gem)}
                        <img src={artUrl(gemFile(gem)!)} alt="" draggable="false" />
                      {:else if gemArts.size}
                        <span class="noicon" aria-hidden="true">{gem.name.slice(0, 1)}</span>
                      {/if}
                    </span>
                    <span class="gtext">
                      <span class="gname" lang="en">{gem.name}</span>
                      <span class="glvl" lang="en">
                        {#if gem.level}Level {gem.level}{/if}{#if gem.quality}<span class="q">&nbsp;· {gem.quality}% Quality</span>{/if}
                      </span>
                    </span>
                  </div>
                {/each}
              </div>
            {/if}
          {:else}
            <p class="msg">{$t("mybuilds.noGems")}</p>
          {/each}
        </div>
      </div>
    {:else if sub === "items"}
      <div class="pane" in:fade={{ duration: 180 }}>
        {#if build.itemSets.length > 1}
          <div class="steps">
            {#each build.itemSets as s, i}
              <button class={["step", { active: i === itemSet }]} onclick={() => {
                  itemSet = i;
                  manualStep = true;
                  pickStage(s.title);
                }}>
                <span lang="en">{s.title || `Set ${i + 1}`}</span>
              </button>
            {/each}
          </div>
        {/if}
        <div class="item-grid">
          {#each items as { slot, item }, i (slot)}
            {#if item}
              <div class="card item-card" in:fly={{ y: 6, duration: 220, delay: i * 20 }}>
                <div class="ihead">
                  <span class="slot" lang="en">{slot}</span>
                  {#if itemTradeUrl(item, league)}
                    <button class="trade" onclick={() => tradeSearch(itemTradeUrl(item, league))} title={$t("mybuilds.trade")}>
                      <Icon name="search" size={12} />
                    </button>
                  {/if}
                </div>
                {#if item.name}<div class="iname" style="color: {rarityVar(item.rarity === "HINT" && item.base === "Unique" ? "UNIQUE" : item.rarity)}" lang="en">{item.name}</div>{/if}
                {#if item.rarity !== "HINT"}<div class="ibase" style={item.name ? "" : `color: ${rarityVar(item.rarity)}`} lang="en">{item.base}</div>{/if}
                {#if item.implicits.length}
                  <div class="mods imp">
                    {#each item.implicits as m}<div lang="en">{m}</div>{/each}
                  </div>
                {/if}
                {#if item.mods.length}
                  <div class="mods">
                    {#each item.mods as m}<div lang="en">{m}</div>{/each}
                  </div>
                {/if}
                {#if item.corrupted}<div class="corr" lang="en">Corrupted</div>{/if}
              </div>
            {/if}
          {:else}
            <p class="msg">{$t("mybuilds.noItems")}</p>
          {/each}
        </div>
      </div>
    {:else}
      <div class="pane" in:fade={{ duration: 180 }}>
        {#if build.notes.trim()}
          <div class="card notes">
            {#each pobColorRuns(build.notes) as run}<span style={run.color ? `color: ${run.color}` : ""}>{run.text}</span>{/each}
          </div>
        {:else}
          <p class="msg">{$t("mybuilds.noNotes")}</p>
        {/if}
      </div>
    {/if}
  {:else if !error}
    <div class="loading"><span class="spin on"><Icon name="refresh" size={18} /></span></div>
  {/if}
</div>

<style>
  .detail {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 100%;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }
  .back {
    flex: none;
  }
  .flip {
    display: inline-flex;
    transform: rotate(-90deg);
  }
  .title {
    flex: 1 1 260px;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .title > div {
    min-width: 0;
  }
  .bname {
    margin: 2px 0 0;
    font-size: 16px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .title h1 {
    margin: 0;
    overflow-wrap: anywhere;
    line-height: 1.2;
  }
  .sub {
    margin: 2px 0 0;
    color: var(--text-dim);
    font-size: 13px;
  }
  .actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .btn.on {
    box-shadow: 0 0 12px rgba(201, 166, 94, 0.35);
  }
  .icon {
    padding: 6px 9px;
  }
  .danger:hover {
    color: var(--bad);
    border-color: var(--bad);
  }
  .edit {
    flex: 1;
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .edit input {
    flex: 1;
    min-width: 180px;
  }
  .err {
    color: var(--bad);
    padding: 12px 16px;
  }
  .stats {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .stats div {
    display: flex;
    flex-direction: column;
    padding: 8px 14px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--panel);
    min-width: 96px;
  }
  .stats b {
    font-size: 17px;
    color: var(--gold-bright);
    font-variant-numeric: tabular-nums;
  }
  .stats span {
    font-size: 11px;
    color: var(--text-faint);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .subs {
    display: flex;
    gap: 4px;
    border-bottom: 1px solid var(--line);
  }
  .st {
    position: relative;
    padding: 8px 18px 10px;
    background: none;
    border: 0;
    color: var(--text-dim);
    font-size: 14px;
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
  .tree-wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
    flex: 1;
  }
  .steps {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .step {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 12px;
    border-radius: 999px;
    border: 1px solid var(--line-strong);
    background: var(--panel);
    color: var(--text-dim);
    font-size: 12.5px;
    cursor: pointer;
    transition:
      color 150ms ease,
      border-color 150ms ease,
      background 150ms ease;
  }
  .step:hover {
    color: var(--text);
    border-color: var(--gold-dim);
  }
  .step.active {
    color: var(--bg-0);
    background: var(--gold);
    border-color: var(--gold);
    font-weight: 600;
  }
  .step.target:not(.active) {
    border-color: #3ba86a;
  }
  .you {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 1px 6px;
    border-radius: 999px;
    background: #3ba86a;
    color: #08130c;
  }
  .tree-info {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .tree-info b {
    color: var(--text);
  }
  .legend {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    display: inline-block;
  }
  .sw.alloc {
    background: #e0a64a;
    box-shadow: 0 0 6px rgba(224, 166, 74, 0.7);
  }
  .sw.added {
    background: #cfe3ff;
    box-shadow: 0 0 6px rgba(200, 225, 255, 0.8);
  }
  .follow-note {
    margin-left: auto;
  }
  .canvas {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 420px;
    height: calc(100vh - 340px);
    padding: 0;
    overflow: hidden;
  }
  .credit {
    margin: 0;
    font-size: 11px;
  }
  .loading {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    height: 100%;
    min-height: 200px;
    color: var(--text-dim);
  }
  .spin {
    display: inline-flex;
  }
  .spin.on {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .msg {
    color: var(--text-dim);
    padding: 20px;
  }
  .msg.bad {
    color: var(--bad);
  }
  .pane {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .gem-grid,
  .item-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 10px;
  }
  .gem-card,
  .item-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 14px 16px;
  }
  .gem-card.off {
    opacity: 0.5;
  }
  .gem {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 4px 0;
    font-size: 13px;
  }
  /* Soket: oyundaki gibi yuvarlak ikon, rengi gem'in attribute rengi */
  .sock {
    position: relative;
    flex: none;
    width: 46px;
    height: 46px;
    border-radius: 50%;
    overflow: hidden;
    border: 2px solid var(--gc);
    background: radial-gradient(circle at 50% 40%, #1c1814, #070605);
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.8),
      0 0 12px color-mix(in srgb, var(--gc) 45%, transparent),
      inset 0 0 8px rgba(0, 0, 0, 0.9);
  }
  .sock img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  /* Kaynak veride ikonu olmayan gem (bazı Lineage support'lar) */
  .noicon {
    display: grid;
    place-items: center;
    height: 100%;
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--gc);
  }
  .sock::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12), inset 0 -6px 10px rgba(0, 0, 0, 0.55);
    pointer-events: none;
  }
  .gtext {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .gem .gname {
    color: var(--r-gem);
    font-weight: 600;
  }
  .gem.support {
    margin-left: 23px;
    padding-left: 18px;
  }
  .gem.support .sock {
    width: 34px;
    height: 34px;
  }
  /* Support'ları ana gem'e bağlayan çizgi */
  .gem.support::before {
    content: "";
    position: absolute;
    left: 0;
    top: -6px;
    bottom: 50%;
    width: 16px;
    border-left: 2px solid color-mix(in srgb, var(--gc) 55%, #3a3128);
    border-bottom: 2px solid color-mix(in srgb, var(--gc) 55%, #3a3128);
    border-bottom-left-radius: 8px;
  }
  .gem.support .gname {
    color: var(--text);
    font-weight: 500;
  }
  .gem.off {
    opacity: 0.45;
  }
  .gem.off .gname {
    text-decoration: line-through;
  }
  .glvl {
    color: var(--text-dim);
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .q {
    color: var(--text-faint);
  }
  .ihead {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .slot {
    font-size: 11px;
    color: var(--text-faint);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .trade {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: none;
    color: var(--text-dim);
    cursor: pointer;
  }
  .trade:hover {
    color: var(--gold-bright);
    border-color: var(--gold-dim);
  }
  .iname {
    font-weight: 700;
    font-size: 14px;
  }
  .ibase {
    font-size: 13px;
    color: var(--text-dim);
  }
  .mods {
    margin-top: 4px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--mod-implicit);
  }
  .mods.imp {
    padding-bottom: 4px;
    border-bottom: 1px solid var(--line);
    color: var(--mod-rune);
  }
  .corr {
    color: var(--bad);
    font-size: 12px;
    font-weight: 600;
  }
  .notes {
    padding: 16px 20px;
    white-space: pre-wrap;
    line-height: 1.6;
    font-size: 13.5px;
    user-select: text;
    max-width: 900px;
  }
</style>
