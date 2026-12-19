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
