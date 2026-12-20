<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, artUrl, type PassiveTree, type TreeArt, type TreeNode } from "$lib/api";
  import { t } from "$lib/i18n";
  import Icon from "$lib/components/Icon.svelte";

  interface Props {
    tree: PassiveTree;
    className: string;
    ascendancy: string;
    /** Bu adımda alınan node'lar */
    nodes: number[];
    /** Önceki adımın node'ları (fark için); yoksa null */
    prev: number[] | null;
    /** Attribute node seçimleri (id -> s | d | i) */
    attrs?: Record<string, string>;
  }
  let { tree, className, ascendancy, nodes, prev, attrs = {} }: Props = $props();

  // Dokular yokken (ilk indirme, hata) ve çok uzaktayken kullanılan sade renkler
  const C = {
    edge: "#3a3128",
    path: "#8a7448",
    alloc: "#e0a64a",
    added: "#cfe3ff",
    node: "#1d1915",
    ring: "#4a3f33",
    ringBig: "#7a6236",
    allocRing: "#f6d58e",
    addedRing: "#eef6ff",
    hover: "#ffffff",
  };
  const K = { SMALL: 0, NOTABLE: 1, KEYSTONE: 2, JEWEL: 3, ATTR: 4, START: 5, ASC_START: 6, DECO: 7, QUEST: 8 };
  /** Basit çizimde yarıçap */
  const RADIUS = [26, 44, 62, 40, 24, 80, 34, 0, 44];
  /** Oyundaki çerçeveler: [alınmış, alınmamış, alınabilir] */
  const FRAMES: Record<number, [string, string, string]> = {
    0: ["PSSkillFrameActive", "PSSkillFrame", "PSSkillFrameHighlighted"],
    4: ["PSSkillFrameActive", "PSSkillFrame", "PSSkillFrameHighlighted"],
    1: ["NotableFrameAllocated", "NotableFrameUnallocated", "NotableFrameCanAllocate"],
    2: ["KeystoneFrameAllocated", "KeystoneFrameUnallocated", "KeystoneFrameCanAllocate"],
    3: ["JewelFrameAllocated", "JewelFrameUnallocated", "JewelFrameCanAllocate"],
    6: ["AscendancyMiddle", "AscendancyMiddle", "AscendancyMiddle"],
  };
  const ATTR_ICON: Record<string, string> = {
    s: "Art/2DArt/SkillIcons/passives/plusstrength.dds",
    d: "Art/2DArt/SkillIcons/passives/plusdexterity.dds",
    i: "Art/2DArt/SkillIcons/passives/plusintelligence.dds",
  };
  const ATTR_NAME: Record<string, [string, string]> = {
    s: ["Strength", "+5 to Strength"],
    d: ["Dexterity", "+5 to Dexterity"],
    i: ["Intelligence", "+5 to Intelligence"],
  };
  /** Bu yakınlığın altında dokular yerine sade çizim (hız için) */
  const LOD = 0.045;

  /** Oyundaki boyutlar (Path of Building ile aynı; yarıçap) */
  function size(n: TreeNode): { icon: number; frame: number } {
    switch (n.k) {
      case K.NOTABLE:
        return n.asc ? { icon: 54, frame: 100 } : { icon: 54, frame: 80 };
      case K.KEYSTONE:
        return { icon: 82, frame: 120 };
      case K.JEWEL:
        return { icon: 0, frame: 76 };
      case K.ASC_START:
        return { icon: 0, frame: 50 };
      case K.QUEST:
        return { icon: 72, frame: 80 };
      case K.START:
        return { icon: 0, frame: 0 };
      default:
        return n.asc ? { icon: 37, frame: 80 } : { icon: 37, frame: 54 };
    }
  }

  interface V {
    n: TreeNode;
    x: number;
    y: number;
    r: number;
    icon: number;
    frame: number;
  }
  interface E {
    a: V;
    b: V;
    /** yörünge sırası (0 = düz çizgi) */
    orbit: number;
    /** yay: merkez, yarıçap, saat yönünde başlangıç açısı ve genişlik */
    arc: { cx: number; cy: number; r: number; start: number; sweep: number } | null;
  }

  // --- geometri: seçili ascendancy ağacın ortasına (oyundaki gibi) taşınır ---
  const geo = $derived.by(() => {
    const bg = ascendancy ? tree.ascBg?.[ascendancy] : undefined;
    let ox = 0,
      oy = 0;
    if (bg) {
      ox = bg.x;
      oy = bg.y;
    } else {
      const own = tree.nodes.filter((n) => n.asc && n.asc === ascendancy);
      if (own.length) {
        ox = own.reduce((s, n) => s + n.x, 0) / own.length;
        oy = own.reduce((s, n) => s + n.y, 0) / own.length;
      }
    }
    const vs: V[] = [];
    const deco: V[] = [];
    const byId = new Map<number, V>();
    for (const n of tree.nodes) {
      if (n.asc && n.asc !== ascendancy) continue;
      const [x, y] = n.asc ? [n.x - ox, n.y - oy] : [n.x, n.y];
      const sz = size(n);
      const v: V = { n, x, y, r: RADIUS[n.k] ?? 26, ...sz };
      if (n.k === K.DECO) {
        deco.push(v);
        continue;
      }
      vs.push(v);
      byId.set(n.id, v);
    }
    const radii = tree.orbitRadii ?? [];
    const es: E[] = [];
    const nb = new Map<number, number[]>();
    for (const [ia, ib, rad] of tree.edges) {
      const a = byId.get(ia);
      const b = byId.get(ib);
      if (!a || !b) continue;
      (nb.get(ia) ?? nb.set(ia, []).get(ia)!).push(ib);
      (nb.get(ib) ?? nb.set(ib, []).get(ib)!).push(ia);
      let arc: E["arc"] = null;
      let orbit = 0;
      if (rad !== 0) {
        const r = Math.abs(rad);
        const dx = b.x - a.x;
        const dy = b.y - a.y;
        const d = Math.hypot(dx, dy);
        if (d > 0 && r >= d / 2) {
          const h = Math.sqrt(r * r - (d * d) / 4);
          const s = Math.sign(rad);
          const cx = (a.x + b.x) / 2 - (s * h * dy) / d;
          const cy = (a.y + b.y) / 2 + (s * h * dx) / d;
          const a0 = Math.atan2(a.y - cy, a.x - cx);
          const a1 = Math.atan2(b.y - cy, b.x - cx);
          let delta = a1 - a0;
          while (delta > Math.PI) delta -= 2 * Math.PI;
          while (delta < -Math.PI) delta += 2 * Math.PI;
          arc = delta >= 0 ? { cx, cy, r, start: a0, sweep: delta } : { cx, cy, r, start: a1, sweep: -delta };
          orbit = Math.max(0, radii.findIndex((x) => Math.abs(x - r) < 0.5));
        }
      }
      es.push({ a, b, arc, orbit });
    }
    return { vs, es, deco, byId, nb };
  });

  // --- alınmış node'lar ---
  const alloc = $derived.by(() => {
    const s = new Set(nodes);
    for (const v of geo.vs) {
      if (v.n.k === K.START && v.n.classes?.includes(className)) s.add(v.n.id);
      if (v.n.k === K.ASC_START && v.n.asc === ascendancy) s.add(v.n.id);
    }
    return s;
  });
  const added = $derived.by(() => {
    if (!prev) return new Set<number>();
    const p = new Set(prev);
    return new Set(nodes.filter((id) => !p.has(id)));
  });
  /** Alınmamış ama komşusu alınmış (oyunda "alınabilir" çerçevesi) */
  const reachable = $derived.by(() => {
    const s = new Set<number>();
    for (const id of alloc) for (const o of geo.nb.get(id) ?? []) if (!alloc.has(o)) s.add(o);
    return s;
  });
  const shown = (v: V) => !v.n.lk || alloc.has(v.n.id);

  // --- dokular ---
  let art = $state.raw<TreeArt | null>(null);
  let artError = $state("");
  let progress = $state<{ done: number; total: number } | null>(null);
  let centerFile = $state<string | null>(null);
  const imgs = new Map<string, HTMLImageElement>();
  const patterns = new Map<string, CanvasPattern>();

  function img(path: string): HTMLImageElement | null {
    let im = imgs.get(path);
    if (!im) {
      im = new Image();
      im.decoding = "async";
      im.onload = () => draw();
      im.src = artUrl(path);
      imgs.set(path, im);
    }
    return im.complete && im.naturalWidth ? im : null;
  }

  function sprite(ctx: CanvasRenderingContext2D, name: string, x: number, y: number, r: number, off = false): boolean {
    const sp = art?.sprites[name];
    if (!art || !sp) return false;
    const at = art.atlases[sp[0]];
    const im = img(`${art.version}/${off && at.off ? at.off : at.file}`);
    if (!im) return false;
    const [, cell, sx, sy, sw, sh] = sp;
    const col = cell % at.cols;
    const row = Math.floor(cell / at.cols);
    ctx.drawImage(im, col * at.cw + sx, row * at.ch + sy, sw || at.cw, sh || at.ch, x - r, y - r, r * 2, r * 2);
    return true;
  }

  function edgeImage(e: E, state: string): HTMLImageElement | null {
    if (!art) return null;
    const prefix = e.a.n.asc ? "CharacterAscendancy" : e.a.n.pl || e.b.n.pl ? "CharacterPlanned" : "Character";
    const name = `${prefix}${e.orbit ? `Orbit${e.orbit}` : "LineConnector"}${state}`;
    const file = art.images[name];
    return file ? img(`${art.version}/${file}`) : null;
  }

  function drawLine(ctx: CanvasRenderingContext2D, im: HTMLImageElement, e: E) {
    const dx = e.b.x - e.a.x;
    const dy = e.b.y - e.a.y;
    const len = Math.hypot(dx, dy);
    const h = im.naturalHeight;
    let p = patterns.get(im.src);
    if (!p) {
      p = ctx.createPattern(im, "repeat-x") ?? undefined;
      if (!p) return;
      patterns.set(im.src, p);
    }
    ctx.save();
    ctx.translate(e.a.x, e.a.y);
    ctx.rotate(Math.atan2(dy, dx));
    p.setTransform(new DOMMatrix([1, 0, 0, 1, 0, -h / 2]));
    ctx.fillStyle = p;
    ctx.fillRect(0, -h / 2, len, h);
    ctx.restore();
  }

  /** Yay dokusu çeyrek çemberdir: merkeze göre döndürülüp yayın açısına kırpılır */
  function drawArc(ctx: CanvasRenderingContext2D, im: HTMLImageElement, arc: NonNullable<E["arc"]>) {
    const w = im.naturalWidth;
    const h = im.naturalHeight;
    const parts = Math.max(1, Math.ceil(arc.sweep / (Math.PI / 2) - 1e-6));
    const seg = arc.sweep / parts;
    for (let i = 0; i < parts; i++) {
      const s0 = arc.start + i * seg;
      const theta = s0 - (Math.PI / 2 - seg) / 2;
      ctx.save();
      ctx.beginPath();
      ctx.moveTo(arc.cx, arc.cy);
      ctx.arc(arc.cx, arc.cy, w + 8, s0 - 0.003, s0 + seg + 0.003);
      ctx.closePath();
      ctx.clip();
      ctx.translate(arc.cx, arc.cy);
      ctx.rotate(theta - Math.PI);
      ctx.drawImage(im, -w, -h, w, h);
      ctx.restore();
    }
  }

  // --- görünüm ---
  let canvas: HTMLCanvasElement;
  let wrap: HTMLDivElement;
  let w = $state(0);
  let h = $state(0);
  let view = { s: 0.05, tx: 0, ty: 0 };
  let hover = $state.raw<V | null>(null);
  let tip = $state({ x: 0, y: 0 });
  let raf = 0;

  function fit() {
    if (!w || !h) return;
    const pts = geo.vs.filter((v) => alloc.has(v.n.id) && v.n.k !== K.START);
    const use = pts.length > 3 ? pts : geo.vs;
    let x0 = Infinity,
      y0 = Infinity,
      x1 = -Infinity,
      y1 = -Infinity;
    for (const v of use) {
      x0 = Math.min(x0, v.x);
      y0 = Math.min(y0, v.y);
      x1 = Math.max(x1, v.x);
      y1 = Math.max(y1, v.y);
    }
    const pad = 600;
    const s = Math.min(w / (x1 - x0 + pad * 2), h / (y1 - y0 + pad * 2), 0.5);
    view = { s, tx: w / 2 - ((x0 + x1) / 2) * s, ty: h / 2 - ((y0 + y1) / 2) * s };
    draw();
  }

  function draw() {
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(paint);
  }

  function paint() {
    const ctx = canvas?.getContext("2d");
    if (!ctx || !w || !h) return;
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    const { s, tx, ty } = view;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    ctx.setTransform(dpr * s, 0, 0, dpr * s, dpr * tx, dpr * ty);
    ctx.imageSmoothingQuality = "high";

    // Görünür alan (dünya koordinatı) dışındakileri atla
    const m = 420;
    const vx0 = -tx / s - m,
      vy0 = -ty / s - m,
      vx1 = (w - tx) / s + m,
      vy1 = (h - ty) / s + m;
    const inView = (v: { x: number; y: number }) => v.x > vx0 && v.x < vx1 && v.y > vy0 && v.y < vy1;
    const textured = !!art && s >= LOD;

    // Orta: sınıf / ascendancy görseli ve çerçevesi
    if (art) {
      const c = centerFile ? img(centerFile) : null;
      if (c) ctx.drawImage(c, -1500, -1500, 3000, 3000);
      const start = geo.vs.find((v) => v.n.k === K.START && v.n.classes?.includes(className));
      const glow = art.sprites["BGTreeActive"];
      if (start && glow) {
        ctx.save();
        ctx.rotate(Math.PI / 2 + Math.atan2(start.y, start.x));
        sprite(ctx, "BGTreeActive", 0, 0, 2000);
        ctx.restore();
      }
      sprite(ctx, "BGTree", 0, 0, 2000);
    }

    // Desenler: alınmış notable'ın deseni yanar, diğerleri soluk
    if (textured) {
      for (const v of geo.deco) {
        if (v.n.fx === undefined || !inView(v)) continue;
        ctx.globalAlpha = 0.15;
        sprite(ctx, tree.strings[v.n.fx], v.x, v.y, 380);
      }
      for (const v of geo.vs) {
        if (v.n.fx === undefined || !inView(v) || !shown(v)) continue;
        ctx.globalAlpha = alloc.has(v.n.id) ? 1 : 0.15;
        sprite(ctx, tree.strings[v.n.fx], v.x, v.y, 380);
      }
      ctx.globalAlpha = 1;
    }

    // Bağlantılar
    const edgeState = (e: E) => {
      const aa = alloc.has(e.a.n.id);
      const ba = alloc.has(e.b.n.id);
      if (aa && ba) return added.has(e.a.n.id) || added.has(e.b.n.id) ? "added" : "Active";
      return aa || ba ? "Intermediate" : "Normal";
    };
    const visibleEdges = geo.es.filter((e) => (inView(e.a) || inView(e.b) || e.arc) && shown(e.a) && shown(e.b));
    if (textured) {
      for (const pass of ["Normal", "Intermediate", "Active", "added"]) {
        for (const e of visibleEdges) {
          if (edgeState(e) !== pass) continue;
          if (e.arc && !inView({ x: e.arc.cx, y: e.arc.cy }) && !inView(e.a) && !inView(e.b)) continue;
          const im =
            pass === "added"
              ? edgeImage({ ...e, a: { ...e.a, n: { ...e.a.n, asc: undefined, pl: true } } }, "Active")
              : edgeImage(e, pass);
          if (!im) continue;
          if (e.arc) drawArc(ctx, im, e.arc);
          else drawLine(ctx, im, e);
        }
      }
    } else {
      const edgePath = (e: E) => {
        ctx.moveTo(e.a.x, e.a.y);
        if (e.arc) {
          const fwd = Math.hypot(e.a.x - (e.arc.cx + e.arc.r * Math.cos(e.arc.start)), e.a.y - (e.arc.cy + e.arc.r * Math.sin(e.arc.start))) < 1;
          if (fwd) ctx.arc(e.arc.cx, e.arc.cy, e.arc.r, e.arc.start, e.arc.start + e.arc.sweep);
          else ctx.arc(e.arc.cx, e.arc.cy, e.arc.r, e.arc.start + e.arc.sweep, e.arc.start, true);
        } else ctx.lineTo(e.b.x, e.b.y);
      };
      const lw = Math.max(10, 1.2 / s);
      ctx.lineCap = "round";
      const layers: [string, string, number][] = [
        ["Normal", C.edge, lw],
        ["Intermediate", C.path, lw],
        ["Active", C.alloc, lw * 1.6],
        ["added", C.added, lw * 1.6],
      ];
      for (const [state, color, width] of layers) {
        ctx.beginPath();
        for (const e of visibleEdges) if (edgeState(e) === state) edgePath(e);
        ctx.strokeStyle = color;
        ctx.lineWidth = width;
        ctx.stroke();
      }
    }

    // Node'lar
    if (textured) {
      for (const v of geo.vs) {
        if (!inView(v) || !shown(v)) continue;
        const id = v.n.id;
        const on = alloc.has(id) || v === hover;
        const isAdded = added.has(id);
        if (isAdded) {
          const g = ctx.createRadialGradient(v.x, v.y, v.frame * 0.4, v.x, v.y, v.frame * 1.45);
          g.addColorStop(0, "rgba(200, 225, 255, 0.55)");
          g.addColorStop(1, "rgba(200, 225, 255, 0)");
          ctx.fillStyle = g;
          ctx.beginPath();
          ctx.arc(v.x, v.y, v.frame * 1.45, 0, Math.PI * 2);
          ctx.fill();
        }
        const frames = v.n.ov
          ? (v.n.ov.map((i) => tree.strings[i]) as [string, string, string])
          : FRAMES[v.n.k];
        const frame = frames ? frames[on ? 0 : reachable.has(id) ? 2 : 1] : null;
        // Görev ödülü çerçevesi dolu bir disktir; ikonun altına çizilir
        if (v.n.k === K.QUEST && frame) sprite(ctx, frame, v.x, v.y, v.frame);
        if (v.n.k === K.JEWEL && frame) {
          sprite(ctx, frame, v.x, v.y, v.frame);
          continue;
        }
        if (v.icon) {
          const choice = v.n.k === K.ATTR ? attrs[String(id)] : undefined;
          const icon = choice ? ATTR_ICON[choice] : v.n.ic !== undefined ? tree.strings[v.n.ic] : "";
          if (icon) sprite(ctx, icon, v.x, v.y, v.icon, !on);
        }
        if (frame && v.n.k !== K.QUEST) {
          if (v.n.k === K.ASC_START && !on) ctx.globalAlpha = 0.5;
          sprite(ctx, frame, v.x, v.y, v.frame);
          ctx.globalAlpha = 1;
        }
      }
    } else {
      const minR = 1.6 / s;
      for (const pass of [0, 1, 2]) {
        for (const v of geo.vs) {
          if (!inView(v) || !shown(v)) continue;
          const isAdded = added.has(v.n.id);
          const isAlloc = alloc.has(v.n.id);
          if ((pass === 0 && isAlloc) || (pass === 1 && (!isAlloc || isAdded)) || (pass === 2 && !isAdded)) continue;
          const r = Math.max(v.r, minR);
          ctx.beginPath();
          if (v.n.k === K.KEYSTONE) {
            for (let i = 0; i < 8; i++) {
              const a = (i / 8) * Math.PI * 2 + Math.PI / 8;
              ctx[i ? "lineTo" : "moveTo"](v.x + r * Math.cos(a), v.y + r * Math.sin(a));
            }
            ctx.closePath();
          } else if (v.n.k === K.JEWEL) {
            ctx.moveTo(v.x, v.y - r);
            ctx.lineTo(v.x + r, v.y);
            ctx.lineTo(v.x, v.y + r);
            ctx.lineTo(v.x - r, v.y);
            ctx.closePath();
          } else {
            ctx.arc(v.x, v.y, r, 0, Math.PI * 2);
          }
          ctx.fillStyle = pass === 0 ? C.node : pass === 1 ? C.alloc : C.added;
          ctx.fill();
          ctx.lineWidth = Math.max(v.n.k >= 1 ? 8 : 5, 1 / s);
          ctx.strokeStyle =
            pass === 0 ? (v.n.k === K.NOTABLE || v.n.k === K.KEYSTONE ? C.ringBig : C.ring) : pass === 1 ? C.allocRing : C.addedRing;
          ctx.stroke();
        }
      }
      if (hover) {
        ctx.beginPath();
        ctx.arc(hover.x, hover.y, Math.max(hover.r, minR) + Math.max(14, 3 / s), 0, Math.PI * 2);
        ctx.lineWidth = Math.max(6, 1.5 / s);
        ctx.strokeStyle = C.hover;
        ctx.stroke();
      }
    }

    // Yakınlaşınca alınmış notable/keystone adları
    if (s > 0.12) {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.font = "600 11px Inter Variable, Segoe UI, sans-serif";
      ctx.textAlign = "center";
      ctx.fillStyle = "#e8dfcf";
      ctx.shadowColor = "#000";
      ctx.shadowBlur = 4;
      for (const v of geo.vs) {
        if (!inView(v) || !(v.n.k === K.NOTABLE || v.n.k === K.KEYSTONE) || !alloc.has(v.n.id)) continue;
        const r = textured ? v.frame : v.r;
        ctx.fillText(v.n.name, v.x * s + tx, (v.y + r) * s + ty + 13);
      }
      ctx.shadowBlur = 0;
    }
  }

  // --- etkileşim ---
  let drag = $state<{ x: number; y: number; tx: number; ty: number; moved: boolean } | null>(null);

  function zoomAt(px: number, py: number, f: number) {
    const s = Math.min(1.5, Math.max(0.015, view.s * f));
    const k = s / view.s;
    view = { s, tx: px - (px - view.tx) * k, ty: py - (py - view.ty) * k };
    draw();
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const r = canvas.getBoundingClientRect();
    zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-e.deltaY * 0.0015));
  }

  function pick(px: number, py: number): V | null {
    const wx = (px - view.tx) / view.s;
    const wy = (py - view.ty) / view.s;
    const textured = !!art && view.s >= LOD;
    let best: V | null = null;
    let bd = Infinity;
    for (const v of geo.vs) {
      if (!shown(v) || v.n.k === K.START) continue;
      const d = Math.hypot(v.x - wx, v.y - wy);
      const base = textured ? Math.max(v.frame * 0.8, v.icon) : v.r;
      const lim = Math.max(base, 1.6 / view.s) + 6 / view.s;
      if (d < lim && d < bd) {
        best = v;
        bd = d;
      }
    }
    return best;
  }

  function onDown(e: PointerEvent) {
    canvas.setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, tx: view.tx, ty: view.ty, moved: false };
  }

  function onMove(e: PointerEvent) {
    const r = canvas.getBoundingClientRect();
    if (drag) {
      const dx = e.clientX - drag.x;
      const dy = e.clientY - drag.y;
      if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true;
      view = { ...view, tx: drag.tx + dx, ty: drag.ty + dy };
      hover = null;
      draw();
      return;
    }
    const v = pick(e.clientX - r.left, e.clientY - r.top);
    if (v !== hover) {
      hover = v;
      draw();
    }
    tip = { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  function onUp() {
    drag = null;
  }

  onMount(() => {
    const ro = new ResizeObserver(() => {
      const first = !w;
      w = wrap.clientWidth;
      h = wrap.clientHeight;
      if (first) fit();
      else draw();
    });
    ro.observe(wrap);
    let unlisten: (() => void) | undefined;
    let alive = true;
    listen<{ done: number; total: number }>("tree-art", (e) => {
      progress = e.payload.done < e.payload.total ? e.payload : null;
    })
      .then((u) => (alive ? (unlisten = u) : u()))
      .catch(() => {});
    api
      .treeArt(tree.version)
      .then((m) => {
        if (!alive) return;
        art = m;
        progress = null;
        // Atlasları ve bağlantı dokularını önceden yükle
        for (const a of m.atlases) {
          img(`${m.version}/${a.file}`);
          if (a.off) img(`${m.version}/${a.off}`);
        }
        for (const f of new Set(Object.values(m.images))) img(`${m.version}/${f}`);
        draw();
      })
      .catch((e) => {
        if (!alive) return;
        progress = null;
        artError = String(e);
      });
    return () => {
      alive = false;
      ro.disconnect();
      unlisten?.();
      cancelAnimationFrame(raf);
    };
  });

  // Ortadaki görsel: ascendancy varsa onun, yoksa sınıfın
  $effect(() => {
    const name = (ascendancy && tree.ascBg?.[ascendancy]?.image) || tree.classBg?.[className];
    if (!art || !name || !(name in art.centers)) return;
    let alive = true;
    api
      .treeCenter(tree.version, name)
      .then((f) => {
        if (alive) {
          centerFile = f;
          draw();
        }
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  });

  // Ağaç ya da build değişince sığdır; adım değişince sadece yeniden çiz
  $effect(() => {
    void geo;
    void ascendancy;
    fit();
  });
  $effect(() => {
    void alloc;
    void added;
    void attrs;
    draw();
  });

  const kindLabel = (k: number) =>
    ["", $t("tree.notable"), $t("tree.keystone"), $t("tree.jewel"), "", $t("tree.start"), $t("tree.ascStart"), "", ""][k] ?? "";
  const hoverAttr = $derived(hover && hover.n.k === K.ATTR ? ATTR_NAME[attrs[String(hover.n.id)] ?? ""] : undefined);
  const hoverLines = $derived(hoverAttr ? [hoverAttr[1]] : (hover?.n.stats ?? []));
</script>

<div class="tree" bind:this={wrap}>
  <canvas
    bind:this={canvas}
    style="width: {w}px; height: {h}px"
    onwheel={onWheel}
    onpointerdown={onDown}
    onpointermove={onMove}
    onpointerup={onUp}
    onpointerleave={() => {
      if (!drag && hover) {
        hover = null;
        draw();
      }
    }}
    class={{ grab: !!drag }}
  ></canvas>

  <div class="tools">
    <button class="tb" onclick={() => zoomAt(w / 2, h / 2, 1.4)} title={$t("tree.zoomIn")}>+</button>
    <button class="tb" onclick={() => zoomAt(w / 2, h / 2, 1 / 1.4)} title={$t("tree.zoomOut")}>−</button>
    <button class="tb" onclick={fit} title={$t("tree.fit")}><Icon name="max" size={13} /></button>
  </div>

  {#if progress}
    <div class="status">
      <span class="spin"></span>
      {$t("tree.artLoading", { done: progress.done, total: progress.total })}
    </div>
  {:else if artError}
    <div class="status faint" title={artError}>{$t("tree.artError")}</div>
  {/if}

  {#if hover}
    <div
      class={["tip", { up: tip.y + 16 > h - 160 }]}
      style="left: {Math.min(tip.x + 16, w - 300)}px; top: {tip.y + 16 > h - 160 ? tip.y - 16 : tip.y + 16}px"
    >
      <div class="tn" lang="en">
        {hoverAttr ? hoverAttr[0] : hover.n.name}
        {#if kindLabel(hover.n.k)}<span class="tk">{kindLabel(hover.n.k)}</span>{/if}
      </div>
      {#each hoverLines as line}
        <div class="ts" lang="en">{line}</div>
      {/each}
      {#if added.has(hover.n.id)}
        <div class="tf added">{$t("tree.newHere")}</div>
      {:else if alloc.has(hover.n.id)}
        <div class="tf alloc">{$t("tree.taken")}</div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .tree {
    position: relative;
    flex: 1;
    width: 100%;
    min-height: 360px;
    overflow: hidden;
    border-radius: var(--radius-sm);
    background:
      radial-gradient(ellipse at center, rgba(201, 166, 94, 0.04), transparent 70%),
      #080706;
  }
  canvas {
    display: block;
    cursor: crosshair;
    touch-action: none;
  }
  canvas.grab {
    cursor: grabbing;
  }
  .tools {
    position: absolute;
    right: 10px;
    top: 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .tb {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line-strong);
    background: var(--panel);
    color: var(--text-dim);
    font-size: 16px;
    cursor: pointer;
    transition:
      color 150ms ease,
      border-color 150ms ease;
  }
  .tb:hover {
    color: var(--gold-bright);
    border-color: var(--gold-dim);
  }
  .status {
    position: absolute;
    left: 10px;
    bottom: 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: rgba(12, 10, 9, 0.85);
    font-size: 11.5px;
    color: var(--text-dim);
  }
  .spin {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 2px solid var(--gold-dim);
    border-top-color: transparent;
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .tip {
    position: absolute;
    max-width: 290px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line-strong);
    background: rgba(12, 10, 9, 0.96);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
    pointer-events: none;
    font-size: 12px;
    z-index: 2;
  }
  .tip.up {
    transform: translateY(-100%);
  }
  .tn {
    color: var(--gold-bright);
    font-weight: 600;
    margin-bottom: 4px;
  }
  .tk {
    margin-left: 6px;
    color: var(--text-faint);
    font-weight: 500;
    font-size: 11px;
  }
  .ts {
    color: var(--mod-implicit);
    line-height: 1.45;
  }
  .tf {
    margin-top: 6px;
    font-size: 11px;
    font-weight: 600;
  }
  .tf.alloc {
    color: #e0b85a;
  }
  .tf.added {
    color: #cfe3ff;
  }
</style>
