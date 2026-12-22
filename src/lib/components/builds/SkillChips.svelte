<script lang="ts">
  import { artUrl } from "$lib/api";
  import { gemIcon } from "$lib/buildArt";

  // İlk skill'in adı da yazılır, diğerleri yalnız ikon (adı üzerine gelince çıkar)
  let { skills }: { skills: string[] } = $props();
</script>

<span class="chips" lang="en">
  {#each skills as s, i (s)}
    <span class="chip" title={s}>
      <span class="ic">
        {#await gemIcon(s) then a}
          {#if a?.file}<img src={artUrl(a.file)} alt={i ? s : ""} draggable="false" />{:else}{s.slice(0, 1)}{/if}
        {/await}
      </span>
      {#if i === 0}<span class="nm">{s}</span>{/if}
    </span>
  {/each}
</span>

<style>
  .chips {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .chip:not(:first-child) {
    flex: none;
  }
  .ic {
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    overflow: hidden;
    display: grid;
    place-items: center;
    font-size: 11px;
    color: var(--gold-dim);
    background: #0a0908;
    box-shadow: 0 0 0 1px var(--line);
  }
  img {
    width: 100%;
    height: 100%;
    display: block;
  }
  .nm {
    font-size: 11.5px;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
