// Sadece geliştirmede, arayüz Tauri dışında (normal tarayıcıda) açıldığında
// devreye girer: Rust komutlarını örnek verilerle taklit eder. Böylece
// arayüz `npm run dev` + tarayıcı ile hızlıca denenebilir.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";

export function installDevMock() {
  if (!import.meta.env.DEV || "__TAURI_INTERNALS__" in window) return;
  const label = location.pathname.startsWith("/overlay")
    ? "overlay"
    : location.pathname.startsWith("/route")
      ? "route"
      : "main";
  mockWindows(label, "main", "overlay", "route");
  mockIPC((cmd) => {
    switch (cmd) {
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
      case "plugin:event|listen":
        return 1;
      default:
        return null;
    }
  });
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
