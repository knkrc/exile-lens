import { readable } from "svelte/store";
import { listen } from "@tauri-apps/api/event";
import { api } from "$lib/api";
import type { CampaignState } from "./route";

/** Rust log izleyicisinden gelen canlı kampanya durumu */
export const campaign = readable<CampaignState | null>(null, (set) => {
  api.campaignState().then(set).catch(() => {});
  const un = listen<CampaignState>("campaign", (e) => set(e.payload));
  return () => {
    un.then((f) => f());
  };
});
