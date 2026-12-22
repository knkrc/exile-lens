// Sadece geliştirmede, arayüz Tauri dışında (normal tarayıcıda) açıldığında
// devreye girer: Rust komutlarını örnek verilerle taklit eder. Böylece
// arayüz `npm run dev` + tarayıcı ile hızlıca denenebilir.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";

export function installDevMock() {
  if (!import.meta.env.DEV || "__TAURI_INTERNALS__" in window) return;
  const label = location.pathname.startsWith("/overlay")
    ? "overlay"
    : location.pathname.startsWith("/route")
      ? "route"
      : "main";
  mockWindows(label, "main", "overlay", "route");
  // ?levelup: 1,5 sn sonra karakter level atlamış gibi "campaign" olayı gönderir
  if (new URLSearchParams(location.search).has("levelup")) {
    setTimeout(() => emit("campaign", { ...mockCampaign(), charLevel: 31 }), 1500);
  }
  // Oyun dokuları: `cargo test real_art_all` ile static/devart altına üretilir (repo'ya girmez)
  (window as { __EL_DEVART__?: string }).__EL_DEVART__ = "/devart/";
  mockIPC((cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    switch (cmd) {
      case "passive_tree":
        return fetch("/devart/tree.json")
          .then((r) => (r.ok ? r.json() : Promise.reject()))
          .catch(() => mockTree());
      case "tree_art":
        return fetch("/devart/1_0/manifest.json").then((r) => (r.ok ? r.json() : Promise.reject("no-art")));
      case "tree_center":
        return `1_0/center/${String(a.name)}.png`;
      case "gem_art":
        return (a.gems as { name: string }[]).map((g) => MOCK_GEMS[g.name] ?? null);
      case "discover_list":
        return {
          fetchedAt: Math.floor(Date.now() / 1000) - 120,
          stale: false,
          builds: [
            { ...MOCK_FOUND, id: "m1", mainSkill: "Fireball", className: "Witch", ascendancy: "Infernalist", hot: 0 },
            { ...MOCK_FOUND, id: "m2", mainSkill: "Flame Wall", className: "Sorceress", ascendancy: "Stormweaver", hot: null },
          ],
        };
      case "discover_get":
        return mockLib.get(String(a.id));
      case "discover_save":
        return a.id;
      case "library_list":
        return mockLib.list();
      case "library_get":
        return mockLib.get(String(a.id));
      case "library_follow":
        mockLib.follow = (a.id as string | null) ?? null;
        return null;
      case "library_update": {
        const e = mockLib.entries.find((x) => x.id === a.id);
        if (e) Object.assign(e, { name: a.name || e.name, source: a.source ?? "" });
        return null;
      }
      case "library_delete":
        mockLib.entries = mockLib.entries.filter((x) => x.id !== a.id);
        return null;
      case "follow_info":
        return mockLib.followInfo();
      case "clipboard_pob":
        return null;
      case "pob_preview":
        throw "not-a-code";
      case "get_settings":
        return {
          language: "tr",
          league: "",
          hotkeyPriceQuick: "F2",
          hotkeyPriceDetailed: "Shift+F2",
          clientLogPath: "",
          restoreClipboard: true,
          onlineOnly: true,
          overlayHideOnBlur: true,
          routeWidget: true,
          hotkeyRouteToggle: "Ctrl+Shift+R",
        };
      case "campaign_state":
        return mockCampaign();
      case "build_popularity":
        return {
          fetchedAt: Math.floor(Date.now() / 1000) - 300,
          leagues: [
            ["Conquerors of Wraeclast", "conquerorsofwraeclast", 124053, false, false],
            ["HC Conquerors of Wraeclast", "conquerorsofwraeclasthc", 4975, true, false],
            ["SSF Conquerors of Wraeclast", "conquerorsofwraeclastssf", 6645, false, true],
            ["Standard", "standard", 514, false, false],
          ].map(([name, url, total, hardcore, ssf]) => ({
            name,
            url,
            total,
            hardcore,
            ssf,
            classes: [
              ["Master at Arms", 23.05, 1],
              ["Acolyte of Chayula", 13.44, 1],
              ["Infiltrator", 9.99, -1],
              ["Deadeye", 6.31, -1],
              ["Infernalist", 5.97, -1],
              ["Gemling Legionnaire", 5.61, 1],
              ["Assassin", 4.48, -1],
              ["Titan", 4.12, 1],
              ["Blood Mage", 2.97, 1],
              ["Knight", 2.69, 1],
            ].map(([c, p, tr]) => ({ class: c, percentage: p, trend: tr })),
          })),
        };
      case "open_guide":
        return null;
      case "character_stats":
        return mockCharStats();
      case "route_get_layout":
        return { x: null, y: null, collapsed: new URLSearchParams(location.search).has("bar") };
      case "trade_leagues":
        return [{ id: "Conquerors of Wraeclast", text: "Conquerors of Wraeclast" }];
      case "has_poesessid":
      case "game_focused":
        return false;
      default:
        return null;
    }
  }, { shouldMockEvents: true });
}

/** Tarayıcı önizlemesi için uydurma karakter verisi (gerçek bir hesaba ait değil). */
function mockCharStats() {
  const now = Math.floor(Date.now() / 1000 - new Date().getTimezoneOffset() * 60);
  const start = now - 5 * 86400;
  const levels = [];
  let play = 0;
  for (let l = 2; l <= 72; l++) {
    play += 60 + l * l * 2.2 + (l % 7) * 90;
    levels.push({ level: l, at: start + play * 1.4, play: Math.round(play), area: l < 66 ? `G${Math.min(6, Math.ceil(l / 11))}_2` : "MapVaalFactory" });
  }
  const act = (n: number, w: number) => ({
    act: String(n),
    time: { world: w, town: Math.round(w * 0.22), hideout: Math.round(w * 0.05), trial: n === 2 || n === 3 ? 1100 : 0 },
    deaths: n + 2,
    startLevel: (n - 1) * 11 + 1,
    endLevel: n * 11,
    zones: [
      { id: `G${n}_1`, name: ["The Riverbank", "Vastiri Outskirts", "Sandswept Marsh", "Kingsmarch", "Oriath Harbour", "Corrupted Expanse"][n - 1], secs: Math.round(w * 0.3), deaths: 1, visits: 3 },
      { id: `G${n}_2`, name: ["Clearfell", "Traitor's Passage", "Infested Barrens", "Isle of Kin", "Noble Terraces", "Asala's Dream"][n - 1], secs: Math.round(w * 0.45), deaths: n, visits: 2 },
      { id: `G${n}_3`, name: ["Mud Burrow", "The Halani Gates", "The Venom Crypts", "Volcanic Warrens", "Square of the Saviour", "Shattered Lands"][n - 1], secs: Math.round(w * 0.25), deaths: 1, visits: 4 },
    ],
  });
  const maps = ["The Assembly", "Burial Bog", "Savannah", "Mire", "Sandspit", "Hidden Grotto"].map((name, i) => ({
    id: `Map${i}`,
    name,
    level: 66 + i,
    started: now - (i + 1) * 1500,
    secs: 380 + i * 95,
    deaths: i === 2 ? 1 : 0,
    charLevel: 70 + Math.floor(i / 3),
    levelsGained: i === 1 ? 1 : 0,
  }));
  return {
    logPath: "C:\\…\\Client.txt",
    logEnd: now - 30,
    characters: [
      {
        name: "Mock",
        class: "Witchhunter",
        level: 72,
        deaths: 31,
        firstSeen: start,
        lastSeen: now - 30,
        play: Math.round(play) + 900,
        active: true,
        campaign: { world: 52000, town: 11300, hideout: 2600, trial: 2200 },
        campaignDone: 68100,
        acts: [act(1, 6200), act(2, 9800), act(3, 11800), act(4, 9100), act(5, 8400), act(6, 6700)],
        levels,
        endgame: { maps: 4400, hideout: 1300, town: 260, other: 900, mapCount: 6, mapDeaths: 1 },
        maps,
      },
    ],
  };
}

// --- Build kütüphanesi: gerçek passive tree verisi (PoB, MIT) + uydurma build ---

const TREE_URL =
  "https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/dev/src/TreeData/1_0/tree.json";

interface MockTree {
  version: string;
  nodes: { id: number; x: number; y: number; k: number; name: string; stats?: string[]; asc?: string; classes?: string[] }[];
  edges: [number, number, number][];
}

let treeP: Promise<MockTree> | null = null;

/** Rust'taki passive_tree::process ile aynı dönüşüm (yalnızca geliştirme) */
const MOCK_FOUND = { url: "https://pob.codes/b/mock", level: 90, patch: "1.0", life: "2,410", energyShield: "3,120", dps: "384,000", seen: 0 };

const MOCK_GEMS: Record<string, { file: string | null; color: string }> = {
  Fireball: { file: "gems/Art_2DArt_SkillIcons_4k_SorceressGreaterFireball.png", color: "b" },
  "Flame Wall": { file: "gems/Art_2DArt_SkillIcons_4k_SorceressFlameWall.png", color: "b" },
  "Fire Penetration": { file: "gems/Art_2DArt_SkillIcons_Support_4k_FirePenetrationSupport.png", color: "r" },
  Scattershot: { file: null, color: "g" },
};

function mockTree(): Promise<MockTree> {
  treeP ??= fetch(TREE_URL)
    .then((r) => r.json())
    .then((raw) => {
      const C = raw.constants;
      const nodes: MockTree["nodes"] = [];
      const conns: [number, number, number][] = [];
      for (const [key, n] of Object.entries<any>(raw.nodes)) {
        const id = Number(key);
        if (!Number.isFinite(id) || n.isOnlyImage || n.group == null || n.orbit == null) continue;
        const g = raw.groups[n.group - 1];
        if (!g) continue;
        const r = C.orbitRadii[n.orbit] ?? 0;
        const ang = C.orbitAnglesByOrbit[n.orbit]?.[n.orbitIndex] ?? 0;
        const k = n.classesStart ? 5 : n.isAscendancyStart ? 6 : n.isKeystone ? 2 : n.isNotable ? 1 : n.isJewelSocket ? 3 : n.isAttribute ? 4 : 0;
        nodes.push({ id, x: g.x + r * Math.sin(ang), y: g.y - r * Math.cos(ang), k, name: n.name ?? "", stats: n.stats, asc: n.ascendancyName, classes: n.classesStart });
        for (const c of n.connections ?? []) conns.push([id, c.id, c.orbit ?? 0]);
      }
      const by = new Map(nodes.map((n) => [n.id, n]));
      const seen = new Set<string>();
      const edges: [number, number, number][] = [];
      for (const [x, y, orbit] of conns) {
        const na = by.get(x), nb = by.get(y);
        if (!na || !nb || na.asc !== nb.asc || Math.abs(orbit) >= 2147483647) continue;
        if (na.k === 5 && nb.k === 6) continue;
        const key = `${Math.min(x, y)}-${Math.max(x, y)}`;
        if (seen.has(key)) continue;
        seen.add(key);
        const r = (C.orbitRadii[Math.abs(orbit)] ?? 0) * Math.sign(orbit);
        edges.push(x < y ? [x, y, r] : [y, x, -r]);
      }
      return { version: "1_0", nodes, edges };
    });
  return treeP;
}

/** Başlangıçtan genişleyerek bağlı bir node kümesi üretir */
function grow(tree: MockTree, start: number, count: number, asc?: string): number[] {
  const adj = new Map<number, number[]>();
  for (const [a, b] of tree.edges) {
    (adj.get(a) ?? adj.set(a, []).get(a)!).push(b);
    (adj.get(b) ?? adj.set(b, []).get(b)!).push(a);
  }
  const kind = new Map(tree.nodes.map((n) => [n.id, n]));
  const out: number[] = [];
  const seen = new Set([start]);
  const queue = [start];
  while (queue.length && out.length < count) {
    const cur = queue.shift()!;
    for (const nb of adj.get(cur) ?? []) {
      const n = kind.get(nb);
      if (seen.has(nb) || !n || n.asc !== asc || n.k === 5) continue;
      seen.add(nb);
      out.push(nb);
      queue.push(nb);
      if (out.length >= count) break;
    }
  }
  return out;
}

const mockLib = {
  follow: "m1" as string | null,
  entries: [
    {
      id: "m1",
      name: "Mock Infernalist",
      source: "https://maxroll.gg/poe2/build-guides/example",
      added: Math.floor(Date.now() / 1000) - 86400 * 2,
      summary: { className: "Witch", ascendancy: "Infernalist", level: 90, mainSkill: "Fireball", specs: 3, items: 4, hasNotes: true },
    },
    {
      id: "m2",
      name: "Mock Stormweaver",
      source: "",
      added: Math.floor(Date.now() / 1000) - 86400 * 9,
      summary: { className: "Sorceress", ascendancy: "Stormweaver", level: 68, mainSkill: "Spark", specs: 1, items: 0, hasNotes: false },
    },
  ],
  list() {
    return { builds: this.entries, follow: this.follow };
  },
  async get(id: string) {
    const e = this.entries.find((x) => x.id === id)!;
    const tree = await mockTree();
    const cls = e.summary.className;
    const start = tree.nodes.find((n) => n.k === 5 && n.classes?.includes(cls))!.id;
    const ascStart = tree.nodes.find((n) => n.k === 6 && n.asc === e.summary.ascendancy)?.id;
    const all = grow(tree, start, 115);
    const asc = ascStart ? grow(tree, ascStart, 8, e.summary.ascendancy) : [];
    const sizes = e.summary.specs === 3 ? [30, 70, 115] : [115];
    const titles = e.summary.specs === 3 ? ["Level 1-30", "Level 31-65", "Level 66-90"] : ["Endgame"];
    return {
      className: cls,
      ascendancy: e.summary.ascendancy,
      level: e.summary.level,
      mainSkill: e.summary.mainSkill,
      stats: [["Life", 2410], ["EnergyShield", 3120], ["Mana", 1450], ["Spirit", 140], ["CombinedDPS", 384000]],
      specs: sizes.map((n, i) => ({
        title: titles[i],
        treeVersion: "1_0",
        nodes: [...all.slice(0, n), ...asc.slice(0, i === sizes.length - 1 ? 8 : i * 3)],
        level: e.summary.specs === 3 ? [30, 65, 90][i] : null,
      })),
      activeSpec: sizes.length - 1,
      skillSets: [
        {
          title: "Endgame",
          groups: [
            { label: "Main", slot: "Weapon 1", enabled: true, gems: [
              { name: "Fireball", level: 20, quality: 20, enabled: true, support: false },
              { name: "Fire Penetration", level: 1, quality: 0, enabled: true, support: true },
              { name: "Scattershot", level: 1, quality: 0, enabled: true, support: true },
            ] },
            { label: "", slot: "Body Armour", enabled: true, gems: [
              { name: "Flame Wall", level: 18, quality: 0, enabled: true, support: false },
              { name: "Persistence", level: 1, quality: 0, enabled: false, support: true },
            ] },
          ],
        },
      ],
      activeSkillSet: 0,
      items: e.summary.items
        ? [
            { id: 1, rarity: "RARE", name: "Mock Gaze", base: "Twig Circlet", itemLevel: 80, quality: 20, implicits: [], mods: ["+92 to maximum Energy Shield", "+38% to Fire Resistance", "+24 to Intelligence"], corrupted: false },
            { id: 2, rarity: "UNIQUE", name: "Mock Unique", base: "Silk Robe", itemLevel: 78, quality: 0, implicits: [], mods: ["+120 to maximum Life", "20% increased Spirit"], corrupted: true },
            { id: 3, rarity: "MAGIC", name: "", base: "Sapphire Ring of the Mage", itemLevel: 70, quality: null, implicits: ["+8% to Cold Resistance"], mods: ["+21 to Intelligence"], corrupted: false },
            { id: 4, rarity: "RARE", name: "Mock Grip", base: "Attuned Wand", itemLevel: 81, quality: 0, implicits: ["Grants Skill: Level 1 Mana Drain"], mods: ["Gain 30% of Damage as Extra Fire Damage", "+3 to Level of all Fire Spell Skills"], corrupted: false },
          ]
        : [],
      itemSets: e.summary.items ? [{ title: "Endgame", slots: [["Helmet", 1], ["Body Armour", 2], ["Ring 1", 3], ["Weapon 1", 4]] }] : [],
      activeItemSet: 0,
      notes: e.summary.hasNotes
        ? "^7Örnek notlar (uydurma).\n^xE05030Leveling:^7 Fireball ile başla, act 2'de Flame Wall ekle.\n^8Gri satır."
        : "",
    };
  },
  async followInfo() {
    const e = this.entries.find((x) => x.id === this.follow);
    if (!e) return null;
    const b = await this.get(e.id);
    let prev = new Set<number>();
    return {
      id: e.id,
      name: e.name,
      steps: b.specs.map((s) => {
        const cur = new Set(s.nodes);
        const added = s.nodes.filter((n) => !prev.has(n)).length;
        prev = cur;
        return { title: s.title, level: s.level, added, total: s.nodes.length };
      }),
    };
  },
};

function mockCampaign() {
  return {
    logFound: true,
    logPath: "C:\\…\\Client.txt",
    // ?zone=G3_4 ile başka bir zone denenebilir
    areaId: new URLSearchParams(location.search).get("zone") ?? "G1_4",
    areaName: "The Grelwood",
    areaLevel: 4,
    charName: "Mock",
    charClass: "Mercenary",
    charLevel: 6,
    furthestId: "G1_4",
  };
}
