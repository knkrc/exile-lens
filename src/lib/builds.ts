import type { FollowStep, PobItem } from "./api";

/**
 * Karakter level'ına göre hedeflenen ağaç adımı: level'ı karakterin
 * level'ından büyük ya da eşit olan ilk adım (o level'a gelince ağaç böyle
 * olmalı). Karakter tüm adımları geçtiyse son leveled adım. Başlıklarda
 * level yoksa `null`.
 */
export function stepForLevel(steps: { level: number | null }[], level: number | null | undefined): number | null {
  if (level == null) return null;
  let last: number | null = null;
  for (let i = 0; i < steps.length; i++) {
    const l = steps[i].level;
    if (l == null) continue;
    if (l >= level) return i;
    last = i;
  }
  return last;
}

/** Rota widget'ı için: level atlayınca gösterilecek hatırlatma */
export function followHint(steps: FollowStep[], level: number): { step: FollowStep; index: number } | null {
  const i = stepForLevel(steps, level);
  if (i == null) return null;
  return { step: steps[i], index: i };
}

// PoB renk kodları: ^0-^9 ve ^xRRGGBB
const POB_COLORS: Record<string, string | null> = {
  "0": "#000000",
  "1": "#ff4040",
  "2": "#40ff40",
  "3": "#6f8fff",
  "4": "#ffff60",
  "5": "#d070ff",
  "6": "#40ffff",
  "7": null, // beyaz: varsayılan metin rengi
  "8": "#a0a0a0",
  "9": "#707070",
};

export interface ColoredRun {
  text: string;
  color: string | null;
}

export function pobColorRuns(text: string): ColoredRun[] {
  const out: ColoredRun[] = [];
  let color: string | null = null;
  const re = /\^(x[0-9a-fA-F]{6}|[0-9])/g;
  let last = 0;
  for (let m = re.exec(text); m; m = re.exec(text)) {
    if (m.index > last) out.push({ text: text.slice(last, m.index), color });
    const code = m[1];
    color = code.startsWith("x") ? `#${code.slice(1)}` : POB_COLORS[code];
    // Siyah ve çok koyu renkler koyu temada okunmaz
    if (color === "#000000") color = null;
    last = re.lastIndex;
  }
  if (last < text.length) out.push({ text: text.slice(last), color });
  return out;
}

/** Ekipman yuvalarının gösterim sırası */
const SLOT_ORDER = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring 1",
  "Ring 2",
  "Ring 3",
  "Belt",
];

export function slotRank(slot: string): number {
  const i = SLOT_ORDER.indexOf(slot);
  if (i >= 0) return i;
  if (slot.startsWith("Flask")) return 100 + parseInt(slot.slice(6)) || 100;
  if (slot.startsWith("Charm")) return 200 + parseInt(slot.slice(6)) || 200;
  return 300;
}

/** Trade sitesinde bu item'a benzer ilanlar: unique adıyla, diğerleri base tipiyle */
export function itemTradeUrl(item: PobItem, league: string): string | null {
  if (!league || !item.base) return null;
  const query: Record<string, unknown> = { status: { option: "online" } };
  if (item.rarity === "HINT") {
    // `.build` dosyasındaki öneri: yalnız unique adı aranabilir
    if (item.base !== "Unique") return null;
    query.name = item.name;
  } else if (item.rarity === "UNIQUE" && item.name) {
    query.name = item.name;
    query.type = item.base;
  } else {
    query.type = item.base;
  }
  const q = encodeURIComponent(JSON.stringify({ query, sort: { price: "asc" } }));
  return `https://www.pathofexile.com/trade2/search/poe2/${encodeURIComponent(league)}?q=${q}`;
}

export function rarityVar(r: string): string {
  switch (r) {
    case "UNIQUE":
    case "RELIC":
      return "var(--r-unique)";
    case "RARE":
      return "var(--r-rare)";
    case "MAGIC":
      return "var(--r-magic)";
    default:
      return "var(--r-normal)";
  }
}
