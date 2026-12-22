import { invoke } from "@tauri-apps/api/core";

export type Rarity = "normal" | "magic" | "rare" | "unique" | "currency" | "gem" | "other";
export type ModKind =
  | "implicit"
  | "explicit"
  | "rune"
  | "enchant"
  | "crafted"
  | "fractured"
  | "desecrated";

export interface ItemMod {
  text: string;
  template: string;
  values: number[];
  kind: ModKind;
  affix: "prefix" | "suffix" | null;
  tier: number | null;
  name: string | null;
}

export interface ParsedItem {
  itemClass: string;
  rarity: Rarity | null;
  name: string | null;
  baseType: string;
  itemLevel: number | null;
  quality: number | null;
  levelReq: number | null;
  gemLevel: number | null;
  sockets: number | null;
  stackSize: [number, number] | null;
  corrupted: boolean;
  unidentified: boolean;
  mirrored: boolean;
  properties: { name: string; value: string; augmented: boolean }[];
  mods: ItemMod[];
}

export interface StatFilter {
  /** trade stat id; null ise eşleşmedi */
  id: string | null;
  text: string;
  kind: ModKind;
  value: number | null;
  min: number | null;
  enabled: boolean;
  tier: number | null;
}

export interface Price {
  amount: number;
  currency: string;
}

export interface Listing {
  id: string;
  price: Price | null;
  seller: string;
  online: boolean;
  indexed: string;
  itemName: string;
  itemLevel: number | null;
  corrupted: boolean;
  /** exchange sonuçlarında: kaç adet için bu fiyat */
  stock: number | null;
}

export interface PriceCheckResult {
  item: ParsedItem;
  league: string;
  mode: "search" | "exchange";
  total: number;
  listings: Listing[];
  filters: StatFilter[];
  tradeUrl: string;
  /** Exalted Orb cinsinden tahmini değer (poe.ninja kurlarıyla) */
  estimate: { low: number; median: number; currency: string } | null;
}

export interface Settings {
  language: "tr" | "en";
  league: string;
  hotkeyPriceQuick: string;
  hotkeyPriceDetailed: string;
  clientLogPath: string;
  restoreClipboard: boolean;
  onlineOnly: boolean;
  overlayHideOnBlur: boolean;
  routeWidget: boolean;
  hotkeyRouteToggle: string;
  accountName: string;
}

export interface MarketItem {
  id: string;
  name: string;
  image: string;
  category: string;
  valueDiv: number;
  valueEx: number;
  change: number | null;
  sparkline: number[];
  volumeDiv: number;
}

export interface Market {
  league: string;
  categories: { key: string; label: string; count: number }[];
  items: MarketItem[];
  divineEx: number;
  fetchedAt: number;
}

export interface ModLine {
  kind: "enchant" | "implicit" | "rune" | "fractured" | "explicit" | "desecrated";
  text: string;
  tier: string | null;
}

export interface AccountListing {
  id: string;
  name: string;
  typeLine: string;
  rarity: string;
  ilvl: number | null;
  icon: string;
  w: number;
  h: number;
  stack: number | null;
  corrupted: boolean;
  tab: string;
  x: number | null;
  y: number | null;
  price: { amount: number; currency: string } | null;
  priceEx: number | null;
  indexed: string;
  mods: ModLine[];
}

export interface AccountListings {
  account: string;
  league: string;
  total: number;
  listings: AccountListing[];
  totalEx: number;
  divineEx: number | null;
  tradeUrl: string;
  fetchedAt: number;
}

export interface League {
  id: string;
  text: string;
}

export interface CheckOptions {
  filters?: StatFilter[] | null;
  onlineOnly?: boolean;
}

export interface ClassStat {
  class: string;
  percentage: number;
  trend: number;
}

export interface BuildLeague {
  name: string;
  url: string;
  total: number;
  hardcore: boolean;
  ssf: boolean;
  classes: ClassStat[];
}

export interface Popularity {
  leagues: BuildLeague[];
  fetchedAt: number;
}

// --- Build kütüphanesi (Path of Building) ---

export interface BuildSummary {
  className: string;
  ascendancy: string;
  level: number;
  mainSkill: string | null;
  specs: number;
  items: number;
  hasNotes: boolean;
}

export interface BuildEntry {
  id: string;
  name: string;
  source: string;
  added: number;
  summary: BuildSummary;
}

export interface BuildListing {
  builds: BuildEntry[];
  follow: string | null;
}

/** Keşfet: herkese açık paylaşılmış gerçek build */
export interface FoundBuild {
  id: string;
  url: string;
  mainSkill: string;
  className: string;
  ascendancy: string;
  level: number;
  patch: string;
  life: string;
  energyShield: string;
  dps: string;
  hot: number | null;
  seen: number;
}

export interface FoundListing {
  builds: FoundBuild[];
  fetchedAt: number;
  stale: boolean;
}

export interface PobSpec {
  title: string;
  treeVersion: string;
  nodes: number[];
  level: number | null;
  /** Attribute node seçimleri: id -> s | d | i */
  attrs?: Record<string, "s" | "d" | "i">;
}

export interface PobGem {
  name: string;
  level: number;
  quality: number;
  enabled: boolean;
  support: boolean;
  skillId: string;
  gemId: string;
}

export interface PobSkillGroup {
  label: string;
  slot: string;
  enabled: boolean;
  gems: PobGem[];
}

export interface PobItem {
  id: number;
  rarity: string;
  name: string;
  base: string;
  itemLevel: number | null;
  quality: number | null;
  implicits: string[];
  mods: string[];
  corrupted: boolean;
}

export interface PobBuild {
  className: string;
  ascendancy: string;
  level: number;
  mainSkill: string | null;
  stats: [string, number][];
  specs: PobSpec[];
  activeSpec: number;
  skillSets: { title: string; groups: PobSkillGroup[] }[];
  activeSkillSet: number;
  items: PobItem[];
  itemSets: { title: string; slots: [string, number][] }[];
  activeItemSet: number;
  notes: string;
}

export interface FollowStep {
  title: string;
  level: number | null;
  added: number;
  total: number;
}

export interface FollowInfo {
  id: string;
  name: string;
  steps: FollowStep[];
}

export interface TreeNode {
  id: number;
  x: number;
  y: number;
  /** 0 small, 1 notable, 2 keystone, 3 jewel, 4 attribute, 5 class start, 6 ascendancy start */
  k: number;
  name: string;
  stats?: string[];
  asc?: string;
  /** Başlangıç node'unun sınıfları */
  classes?: string[];
  /** İkon (strings sırası) */
  ic?: number;
  /** Alınınca yanan desen (strings sırası) */
  fx?: number;
  /** Özel çerçeve: alınmış, alınmamış, alınabilir (strings sırası) */
  ov?: [number, number, number];
  /** Bağlantıları "planned" dokusuyla */
  pl?: boolean;
  /** Koşula bağlı: sadece alınmışsa gösterilir */
  lk?: boolean;
}

export interface AscBg {
  x: number;
  y: number;
  image: string;
}

export interface PassiveTree {
  version: string;
  nodes: TreeNode[];
  /** [a, b, arc radius]: 0 = straight; sign = bend direction */
  edges: [number, number, number][];
  strings: string[];
  classBg: Record<string, string>;
  ascBg: Record<string, AscBg>;
  orbitRadii: number[];
}

export interface ArtAtlas {
  file: string;
  off?: string;
  cw: number;
  ch: number;
  cols: number;
  scale: number;
}

export interface TreeArt {
  version: string;
  atlases: ArtAtlas[];
  /** doku adı -> [atlas, hücre, x, y, genişlik, yükseklik] (atlas pikseli, hücre içinde) */
  sprites: Record<string, [number, number, number, number, number, number]>;
  images: Record<string, string>;
  centers: Record<string, number>;
}

export interface GemArt {
  file: string | null;
  /** r | g | b | w */
  color: string;
}

/** Rust'ın sunduğu doku dosyası (art protokolü) */
export function artUrl(path: string): string {
  // Tarayıcı önizlemesi (devmock): dokular static/devart altından
  const dev = typeof window !== "undefined" ? (window as { __EL_DEVART__?: string }).__EL_DEVART__ : undefined;
  if (dev) return dev + path;
  const win = typeof navigator !== "undefined" && /Windows/i.test(navigator.userAgent);
  return win ? `http://art.localhost/${path}` : `art://localhost/${path}`;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  leagues: () => invoke<League[]>("trade_leagues"),
  parseItem: (text: string) => invoke<ParsedItem>("parse_item", { text }),
  priceCheck: (text: string, opts: CheckOptions = {}) =>
    invoke<PriceCheckResult>("price_check", {
      text,
      filters: opts.filters ?? null,
      onlineOnly: opts.onlineOnly ?? null,
    }),
  hideOverlay: () => invoke<void>("hide_overlay"),
  campaignState: () => invoke<import("./campaign/route").CampaignState>("campaign_state"),
  characterStats: () => invoke<CharStats>("character_stats"),
  buildPopularity: (force = false) => invoke<Popularity>("build_popularity", { force }),
  market: (force = false) => invoke<Market>("market", { force }),
  routeGetLayout: () => invoke<{ x: number | null; y: number | null; collapsed: boolean }>("route_get_layout"),
  routeReport: (height: number, hit: [number, number, number, number] | null) =>
    invoke<void>("route_report", { height, hit }),
  routeSetCollapsed: (collapsed: boolean) => invoke<void>("route_set_collapsed", { collapsed }),
  routeClose: () => invoke<void>("route_close"),
  openMarketItem: (name: string, have: string) => invoke<void>("open_market_item", { name, have }),
  accountListings: (force = false) => invoke<AccountListings>("account_listings", { force }),
  openGuide: (url: string, external = false, side = false) => invoke<void>("open_guide", { url, external, side }),
  discoverList: () => invoke<FoundListing>("discover_list"),
  discoverGet: (id: string) => invoke<PobBuild>("discover_get", { id }),
  discoverSave: (id: string) => invoke<string>("discover_save", { id }),
  pobPreview: (code: string) => invoke<BuildSummary>("pob_preview", { code }),
  clipboardPob: () => invoke<[string, BuildSummary, boolean] | null>("clipboard_pob"),
  libraryList: () => invoke<BuildListing>("library_list"),
  libraryAdd: (code: string, name = "", source = "") => invoke<string>("library_add", { code, name, source }),
  libraryUpdate: (id: string, name: string, source: string) => invoke<void>("library_update", { id, name, source }),
  libraryDelete: (id: string) => invoke<void>("library_delete", { id }),
  libraryGet: (id: string) => invoke<PobBuild>("library_get", { id }),
  libraryFollow: (id: string | null) => invoke<void>("library_follow", { id }),
  followInfo: () => invoke<FollowInfo | null>("follow_info"),
  passiveTree: (version?: string) => invoke<PassiveTree>("passive_tree", { version: version ?? null }),
  treeArt: (version?: string) => invoke<TreeArt>("tree_art", { version: version ?? null }),
  treeCenter: (version: string, name: string) => invoke<string>("tree_center", { version, name }),
  gemArt: (gems: { skillId: string; gemId: string; name: string }[]) => invoke<(GemArt | null)[]>("gem_art", { gems }),
  hasPoesessid: () => invoke<boolean>("has_poesessid"),
  setPoesessid: (value: string | null) => invoke<void>("set_poesessid", { value }),
  gameFocused: () => invoke<boolean>("game_focused"),
};

/** Rust tarafındaki hata kodunu okunabilir mesaja çevirmek için */
export function errorCode(e: unknown): string {
  const s = typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
  return s;
}

export function timeAgo(iso: string, t: (k: any, v?: any) => string): string {
  const diff = (Date.now() - new Date(iso).getTime()) / 1000;
  if (!isFinite(diff) || diff < 60) return t("time.now");
  if (diff < 3600) return t("time.m", { n: Math.floor(diff / 60) });
  if (diff < 86400) return t("time.h", { n: Math.floor(diff / 3600) });
  return t("time.d", { n: Math.floor(diff / 86400) });
}

export const currencyShort: Record<string, string> = {
  exalted: "ex",
  divine: "div",
  chaos: "c",
  alch: "alch",
  regal: "regal",
  vaal: "vaal",
  annul: "annul",
  mirror: "mirror",
  transmute: "trans",
  aug: "aug",
  chance: "chance",
};

export function fmtAmount(n: number): string {
  if (n >= 100) return Math.round(n).toLocaleString();
  if (n >= 10) return n.toFixed(1).replace(/\.0$/, "");
  return n.toFixed(2).replace(/\.?0+$/, "");
}

// --- Karakter istatistikleri (Client.txt) ---------------------------------
/** Saniye cinsinden süre dağılımı */
export interface TimeSplit {
  world: number;
  town: number;
  hideout: number;
  trial: number;
}
export interface ZoneStat {
  id: string;
  name: string;
  secs: number;
  deaths: number;
  visits: number;
}
export interface ActStat {
  /** "1".."6" ya da interlude için "I1".. */
  act: string;
  time: TimeSplit;
  deaths: number;
  startLevel: number | null;
  endLevel: number | null;
  zones: ZoneStat[];
}
export interface LevelUp {
  level: number;
  /** Yerel duvar saati, UTC gibi saniye */
  at: number;
  /** O ana kadarki aktif oyun süresi (sn) */
  play: number;
  area: string | null;
}
export interface MapRun {
  id: string;
  name: string;
  level: number;
  started: number;
  secs: number;
  deaths: number;
  charLevel: number;
  levelsGained: number;
}
export interface Endgame {
  maps: number;
  hideout: number;
  town: number;
  other: number;
  mapCount: number;
  mapDeaths: number;
}
export interface Character {
  name: string;
  class: string;
  level: number;
  deaths: number;
  firstSeen: number;
  lastSeen: number;
  play: number;
  active: boolean;
  campaign: TimeSplit;
  campaignDone: number | null;
  acts: ActStat[];
  levels: LevelUp[];
  endgame: Endgame;
  maps: MapRun[];
}
export interface CharStats {
  logPath: string | null;
  logEnd: number;
  characters: Character[];
}
