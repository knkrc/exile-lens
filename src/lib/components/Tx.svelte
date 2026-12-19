<!--
  Büyük harfli başlık/etiket metni. Türkçe arayüzde "i" büyük harfe "İ" olarak
  çevrilir; bu, metindeki İngilizce oyun terimlerini de bozar ("CAMPAİGN").
  Bu terimler lang="en" ile işaretlenir; Türkçe ekleri ("'teki") Türkçe kalır.
-->
<script lang="ts">
  import { locale } from "$lib/i18n";

  let { text }: { text: string } = $props();

  // Sadece "i" içeren terimler önemli; diğerleri iki dilde aynı büyür.
  const TERMS =
    /\b(Campaign|Builds?|Items?|Tier|Guides?|List|Online|Limit|Passive|Points?|Spirit|Trial|Price|Lineage|Life|Mirror|Rising|Ascension)\b/gi;

  const parts = $derived.by(() => {
    if ($locale !== "tr") return [{ s: text, en: false }];
    const out: { s: string; en: boolean }[] = [];
    let last = 0;
    for (const m of text.matchAll(TERMS)) {
      const at = m.index ?? 0;
      if (at > last) out.push({ s: text.slice(last, at), en: false });
      out.push({ s: m[0], en: true });
      last = at + m[0].length;
    }
    if (last < text.length) out.push({ s: text.slice(last), en: false });
    return out;
  });
</script>

{#each parts as p, i (i)}{#if p.en}<span lang="en">{p.s}</span>{:else}{p.s}{/if}{/each}
