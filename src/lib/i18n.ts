import { derived, writable } from "svelte/store";

export type Locale = "tr" | "en";

const tr = {
  "app.name": "Exile Lens",
  "nav.price": "Fiyat",
  "nav.stash": "Stash",
  "nav.builds": "Buildler",
  "nav.campaign": "Kampanya",
  "nav.settings": "Ayarlar",
  "status.gameActive": "Oyun aktif",
  "status.gameInactive": "Oyun bekleniyor",
  "common.soon": "Yakında",
  "common.save": "Kaydet",
  "common.saved": "Kaydedildi",
  "common.clear": "Temizle",
  "common.loading": "Yükleniyor…",
  "common.retry": "Tekrar dene",
  "common.close": "Kapat",

  "price.title": "Fiyat Kontrolü",
  "price.subtitle": "Oyunda bir item'ın üzerine gel ve kısayola bas.",
  "price.howQuick": "Hızlı fiyat",
  "price.howDetailed": "Detaylı arama (mod seçimi)",
  "price.paste": "Ya da item metnini buraya yapıştır",
  "price.pastePlaceholder": "Item Class: Rings\nRarity: Rare\n…",
  "price.check": "Fiyatına bak",
  "price.recent": "Son kontroller",
  "price.noRecent": "Henüz kontrol yok.",
  "price.listings": "ilan",
  "price.estimate": "Tahmini değer",
  "price.lowest": "En düşük",
  "price.median": "Medyan",
  "price.openTrade": "Trade sitesinde aç",
  "price.filters": "Filtreler",
  "price.search": "Ara",
  "price.noResults": "Eşleşen ilan bulunamadı.",
  "price.seller": "Satıcı",
  "price.listed": "İlan",
  "price.unmatched": "Eşleşmeyen satırlar",
  "price.corrupted": "Corrupted",
  "price.ilvl": "iLvl",
  "price.online": "Çevrimiçi",
  "price.anyStatus": "Tümü",
  "price.exchange": "Kur borsası",
  "price.rateLimited": "Trade sitesi limiti doldu, {s} sn sonra tekrar dene.",

  "err.no-item": "Panoda item bulunamadı.",
  "err.not-an-item": "Bu bir PoE2 item metni değil.",
  "err.network": "Bağlantı hatası",

  "time.now": "az önce",
  "time.m": "{n} dk",
  "time.h": "{n} sa",
  "time.d": "{n} gün",

  "settings.title": "Ayarlar",
  "settings.general": "Genel",
  "settings.language": "Dil",
  "settings.league": "League",
  "settings.leagueAuto": "Otomatik (güncel challenge)",
  "settings.hotkeys": "Kısayollar",
  "settings.hotkeyQuick": "Hızlı fiyat kontrolü",
  "settings.hotkeyDetailed": "Detaylı fiyat kontrolü",
  "settings.hotkeyHint": "Kısayollar sadece oyun penceresi öndeyken aktiftir.",
  "settings.restoreClipboard": "Kontrolden sonra panoyu geri yükle",
  "settings.onlineOnly": "Sadece çevrimiçi satıcılar",
  "settings.hideOnBlur": "Odak kaybolunca fiyat panelini kapat",
  "settings.account": "Hesap",
  "settings.poesessid": "POESESSID",
  "settings.poesessidHint":
    "Stash erişimi için gerekli. Windows Kimlik Bilgisi Yöneticisi'nde şifreli saklanır, hiçbir yere gönderilmez (sadece pathofexile.com).",
  "settings.poesessidSet": "Kayıtlı",
  "settings.poesessidNotSet": "Kayıtlı değil",
  "settings.game": "Oyun",
  "settings.clientLog": "Client.txt yolu",
  "settings.clientLogHint": "Boş bırakırsan Steam kurulumundan otomatik bulunur.",

  "stash.title": "Stash",
  "stash.desc": "Stash tab'lerin, içerikleri ve toplam değerleri burada olacak.",
  "builds.title": "Popüler Buildler",
  "builds.desc": "poe.ninja, Mobalytics ve Maxroll'dan popülerliğe göre sıralanmış buildler.",
  "campaign.title": "Kampanya Rotası",
  "campaign.desc": "Girdiğin bölgeyi otomatik algılayıp sıradaki adımı ve ipuçlarını gösteren rehber.",
} as const;

export type Key = keyof typeof tr;

const en: Record<Key, string> = {
  "app.name": "Exile Lens",
  "nav.price": "Price",
  "nav.stash": "Stash",
  "nav.builds": "Builds",
  "nav.campaign": "Campaign",
  "nav.settings": "Settings",
  "status.gameActive": "Game active",
  "status.gameInactive": "Waiting for game",
  "common.soon": "Coming soon",
  "common.save": "Save",
  "common.saved": "Saved",
  "common.clear": "Clear",
  "common.loading": "Loading…",
  "common.retry": "Retry",
  "common.close": "Close",

  "price.title": "Price Check",
  "price.subtitle": "Hover an item in game and press the hotkey.",
  "price.howQuick": "Quick price",
  "price.howDetailed": "Detailed search (pick mods)",
  "price.paste": "Or paste item text here",
  "price.pastePlaceholder": "Item Class: Rings\nRarity: Rare\n…",
  "price.check": "Check price",
  "price.recent": "Recent checks",
  "price.noRecent": "No checks yet.",
  "price.listings": "listings",
  "price.estimate": "Estimated value",
  "price.lowest": "Lowest",
  "price.median": "Median",
  "price.openTrade": "Open on trade site",
  "price.filters": "Filters",
  "price.search": "Search",
  "price.noResults": "No matching listings.",
  "price.seller": "Seller",
  "price.listed": "Listed",
  "price.unmatched": "Unmatched lines",
  "price.corrupted": "Corrupted",
  "price.ilvl": "iLvl",
  "price.online": "Online",
  "price.anyStatus": "Any",
  "price.exchange": "Currency exchange",
  "price.rateLimited": "Trade site rate limit hit, retry in {s}s.",

  "err.no-item": "No item found on the clipboard.",
  "err.not-an-item": "This is not PoE2 item text.",
  "err.network": "Network error",

  "time.now": "just now",
  "time.m": "{n}m",
  "time.h": "{n}h",
  "time.d": "{n}d",

  "settings.title": "Settings",
  "settings.general": "General",
  "settings.language": "Language",
  "settings.league": "League",
  "settings.leagueAuto": "Automatic (current challenge)",
  "settings.hotkeys": "Hotkeys",
  "settings.hotkeyQuick": "Quick price check",
  "settings.hotkeyDetailed": "Detailed price check",
  "settings.hotkeyHint": "Hotkeys are only active while the game window is focused.",
  "settings.restoreClipboard": "Restore clipboard after a check",
  "settings.onlineOnly": "Online sellers only",
  "settings.hideOnBlur": "Close the price panel when it loses focus",
  "settings.account": "Account",
  "settings.poesessid": "POESESSID",
  "settings.poesessidHint":
    "Needed for stash access. Stored encrypted in Windows Credential Manager and only ever sent to pathofexile.com.",
  "settings.poesessidSet": "Saved",
  "settings.poesessidNotSet": "Not saved",
  "settings.game": "Game",
  "settings.clientLog": "Client.txt path",
  "settings.clientLogHint": "Leave empty to detect it from the Steam install.",

  "stash.title": "Stash",
  "stash.desc": "Your stash tabs, their contents and total value will live here.",
  "builds.title": "Popular Builds",
  "builds.desc": "Builds from poe.ninja, Mobalytics and Maxroll, ranked by popularity.",
  "campaign.title": "Campaign Route",
  "campaign.desc": "A guide that detects the zone you enter and shows the next step and tips.",
};

const dicts: Record<Locale, Record<Key, string>> = { tr, en };

export const locale = writable<Locale>("tr");

export const t = derived(locale, ($locale) => {
  const d = dicts[$locale] ?? tr;
  return (key: Key, vars?: Record<string, string | number>) => {
    let s: string = d[key] ?? key;
    if (vars) for (const [k, v] of Object.entries(vars)) s = s.replace(`{${k}}`, String(v));
    return s;
  };
});
