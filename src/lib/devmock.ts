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
          hotkeyPriceQuick: "Ctrl+D",
          hotkeyPriceDetailed: "Alt+D",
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
          areaId: "G1_4",
          areaName: "The Grelwood",
          areaLevel: 4,
          charName: "Mock",
          charClass: "Mercenary",
          charLevel: 6,
          furthestId: "G1_4",
        };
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
