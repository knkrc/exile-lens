import { writable } from "svelte/store";
import { api, type Settings } from "./api";
import { locale } from "./i18n";

export const settings = writable<Settings | null>(null);

/** Build'lerim'de açılması istenen build (guide'dan içe aktarma, Keşfet'ten ekleme) */
export const openBuildId = writable<string | null>(null);

export async function loadSettings() {
  // Pencere, Rust tarafı setup'ı bitirmeden yüklenebiliyor; kısa aralıklarla yeniden dene.
  let s: Settings | undefined;
  for (let i = 0; ; i++) {
    try {
      s = await api.getSettings();
      break;
    } catch (e) {
      if (i >= 8) throw e;
      await new Promise((r) => setTimeout(r, 100 * (i + 1)));
    }
  }
  settings.set(s);
  locale.set(s.language);
  return s;
}

export async function saveSettings(s: Settings) {
  await api.saveSettings(s);
  settings.set(s);
  locale.set(s.language);
}
