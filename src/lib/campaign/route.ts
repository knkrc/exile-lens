import routeJson from "./route.json";
import type { Locale } from "$lib/i18n";

export interface Localized<T> {
  tr: T;
  en: T;
}

export interface Zone {
  id: string;
  name: string;
  level: number;
  act: number;
  town: boolean;
  optional: boolean;
  objective: Localized<string>;
  rewards: Localized<string[]>;
  tips: Localized<string[]>;
  confidence: "high" | "low";
}

export interface CampaignState {
  logFound: boolean;
  logPath: string | null;
  areaId: string | null;
  areaName: string | null;
  areaLevel: number | null;
  charName: string | null;
  charClass: string | null;
  charLevel: number | null;
  furthestId: string | null;
}

export const zones: Zone[] = (routeJson as { zones: Zone[] }).zones;
export const acts: number[] = [...new Set(zones.map((z) => z.act))];
export const zoneIndex = new Map(zones.map((z, i) => [z.id, i]));

export function loc<T>(v: Localized<T>, l: Locale): T {
  const own = v[l];
  const empty = Array.isArray(own) ? own.length === 0 : !own;
  return empty ? v.en : own;
}

/** Rotadaki ilerleme: en ileri bölgenin sırası (-1: yok) */
export function progressIndex(st: CampaignState | null): number {
  if (!st?.furthestId) return -1;
  return zoneIndex.get(st.furthestId) ?? -1;
}

/** Mevcut bölgeden sonraki, kasaba olmayan zorunlu bölgeler */
export function nextZones(fromIndex: number, count: number): Zone[] {
  const out: Zone[] = [];
  for (let i = fromIndex + 1; i < zones.length && out.length < count; i++) {
    if (!zones[i].town && !zones[i].optional) out.push(zones[i]);
  }
  return out;
}

/** Bölge seviyesi ile karakter seviyesi farkına göre uyarı */
export function levelGap(charLevel: number | null, areaLevel: number | null): number | null {
  if (charLevel == null || areaLevel == null) return null;
  return charLevel - areaLevel;
}
