import { api, type GemArt } from "./api";

// Kart görselleri sayfalar arasında bir kez istenir
const portraits = new Map<string, Promise<string | null>>();
const gems = new Map<string, Promise<GemArt | null>>();
let queue: { name: string; done: (a: GemArt | null) => void }[] = [];

export function portrait(name: string): Promise<string | null> {
  let p = portraits.get(name);
  if (!p) {
    p = api.ascPortrait(name).catch(() => {
      portraits.delete(name); // sonraki açılışta yeniden dene
      return null;
    });
    portraits.set(name, p);
  }
  return p;
}

/** Aynı anda istenen ikonlar tek çağrıda toplanır */
export function gemIcon(name: string): Promise<GemArt | null> {
  let p = gems.get(name);
  if (!p) {
    p = new Promise((done) => {
      queue.push({ name, done });
      if (queue.length === 1) queueMicrotask(flush);
    });
    gems.set(name, p);
  }
  return p;
}

function flush() {
  const batch = queue;
  queue = [];
  api
    .gemArt(batch.map((q) => ({ skillId: "", gemId: "", name: q.name })))
    .then((a) => batch.forEach((q, i) => q.done(a[i] ?? null)))
    .catch(() =>
      batch.forEach((q) => {
        gems.delete(q.name);
        q.done(null);
      }),
    );
}
