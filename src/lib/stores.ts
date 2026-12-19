import { writable } from "svelte/store";
import { api, type Settings } from "./api";
import { locale } from "./i18n";

export const settings = writable<Settings | null>(null);

export async function loadSettings() {
  const s = await api.getSettings();
  settings.set(s);
  locale.set(s.language);
  return s;
}

export async function saveSettings(s: Settings) {
  await api.saveSettings(s);
  settings.set(s);
  locale.set(s.language);
}
