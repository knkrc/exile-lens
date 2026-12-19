<script lang="ts">
  import "../app.css";
  import { installDevMock } from "$lib/devmock";
  import { locale } from "$lib/i18n";
  installDevMock();
  let { children } = $props();

  // Büyük harf dönüşümü (ör. "i" → "İ") belge diline göre yapılır; arayüz
  // İngilizceyken Türkçe kurallar uygulanmasın.
  $effect(() => {
    document.documentElement.lang = $locale;
  });
</script>

{@render children()}
