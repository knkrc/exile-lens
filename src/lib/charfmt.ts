// Karakter sayfası için ortak biçimlendirme ve renkler.
import { derived } from "svelte/store";
import { locale } from "$lib/i18n";
import type { TimeSplit } from "$lib/api";

/**
 * Süre dağılımı renkleri (World, Town, Trial, Hideout sırasıyla yan yana
 * çizilir). Koyu yüzeyde (#171411) dataviz doğrulayıcısından geçti:
 * renk körlüğünde komşu çiftler ΔE ≥ 17, normal görüşte ≥ 22.
 */
export const KIND_COLORS = {
  world: "#c4952c",
  town: "#b05fd0",
  trial: "#3ba86a",
  hideout: "#3f8fe8",
} as const;

export type KindKey = keyof typeof KIND_COLORS;
export const KIND_ORDER: KindKey[] = ["world", "town", "trial", "hideout"];

export const splitTotal = (s: TimeSplit) => s.world + s.town + s.trial + s.hideout;

/** Saniye -> "27 sa 9 dk" / "9 dk 20 sn" (iki birim; gün kullanılmaz). */
export const fmtDur = derived(locale, ($l) => (secs: number) => {
  const u = $l === "tr" ? { h: "sa", m: "dk", s: "sn" } : { h: "h", m: "m", s: "s" };
  const s = Math.max(0, Math.round(secs));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  if (h) return `${h} ${u.h} ${m} ${u.m}`;
  if (m) return `${m} ${u.m} ${r} ${u.s}`;
  return `${r} ${u.s}`;
});

/** Log zamanı (yerel duvar saati, UTC gibi saniye) -> tarih/saat metni. */
export const fmtWhen = derived(locale, ($l) => (at: number, withDate = true) =>
  new Date(at * 1000).toLocaleString($l === "tr" ? "tr-TR" : "en-GB", {
    timeZone: "UTC",
    ...(withDate ? { day: "numeric", month: "short" } : {}),
    hour: "2-digit",
    minute: "2-digit",
  }),
);

/** Şu an, log zamanlarıyla aynı ölçekte (yerel duvar saati). */
export const localNow = () => Date.now() / 1000 - new Date().getTimezoneOffset() * 60;

export function actLabel(act: string, t: (k: any, v?: any) => string) {
  return act.startsWith("I") ? t("char.interlude", { n: act.slice(1) }) : t("char.act", { n: act });
}
