<script lang="ts">
  import { onMount } from "svelte";
  import type { PassiveTree, TreeNode } from "$lib/api";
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
  }
  let { tree, className, ascendancy, nodes, prev }: Props = $props();

  // Renkler: altın = alınmış, yeşil = önceki adıma göre yeni
  const C = {
    edge: "#2b2520",
    node: "#1d1915",
    ring: "#4a3f33",
    ringBig: "#7a6236",
    alloc: "#c4952c",
    allocRing: "#f0d28c",
    added: "#3ba86a",
    addedRing: "#9be3b6",
    hover: "#ffffff",
  };
  const RADIUS = [26, 44, 62, 40, 24, 80, 34];

  interface V {
    n: TreeNode;
    x: number;
    y: number;
    r: number;
  }
  interface E {
    a: V;
    b: V;
    /** yay ise merkez ve açılar */
    arc: { cx: number; cy: number; r: number; a0: number; a1: number; ccw: boolean } | null;
  }

  // --- geometri: görünen node'lar (seçili ascendancy ağacın ortasına taşınır) ---
  const geo = $derived.by(() => {
    const ascNodes = tree.nodes.filter((n) => n.asc && n.asc === ascendancy);
    let move = (x: number, y: number): [number, number] => [x, y];
    if (ascNodes.length) {
      const xs = ascNodes.map((n) => n.x);
      const ys = ascNodes.map((n) => n.y);
      const cx = (Math.min(...xs) + Math.max(...xs)) / 2;
      const cy = (Math.min(...ys) + Math.max(...ys)) / 2;
      const span = Math.max(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys), 1);
      const k = Math.min(1, 1500 / span);
      move = (x, y) => [(x - cx) * k, (y - cy) * k];
    }
    const vs: V[] = [];
    const byId = new Map<number, V>();
    for (const n of tree.nodes) {
      if (n.asc && n.asc !== ascendancy) continue;
      const [x, y] = n.asc ? move(n.x, n.y) : [n.x, n.y];
      const v = { n, x, y, r: RADIUS[n.k] ?? 26 };
      vs.push(v);
      byId.set(n.id, v);
    }
    const es: E[] = [];
    for (const [ia, ib, rad] of tree.edges) {
      const a = byId.get(ia);
      const b = byId.get(ib);
      if (!a || !b) continue;
      let arc: E["arc"] = null;
      // Ascendancy küçültüldüğünde yaylar bozulur; orada düz çiz
      if (rad !== 0 && !a.n.asc) {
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
          arc = { cx, cy, r, a0, a1, ccw: delta < 0 };
        }
      }
      es.push({ a, b, arc });
    }
    return { vs, es, byId };
  });

  // --- alınmış node'lar ---
  const alloc = $derived.by(() => {
    const s = new Set(nodes);
    for (const v of geo.vs) {
      if (v.n.k === 5 && v.n.classes?.includes(className)) s.add(v.n.id);
      if (v.n.k === 6 && v.n.asc === ascendancy) s.add(v.n.id);
    }
    return s;
  });
  const added = $derived.by(() => {
    if (!prev) return new Set<number>();
    const p = new Set(prev);
    return new Set(nodes.filter((id) => !p.has(id)));
  });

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
    const pts = geo.vs.filter((v) => alloc.has(v.n.id) && v.n.k !== 5);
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

    // Görünür alan (dünya koordinatı) dışındakileri atla
    const vx0 = -tx / s - 200,
      vy0 = -ty / s - 200,
      vx1 = (w - tx) / s + 200,
      vy1 = (h - ty) / s + 200;
    const inView = (v: V) => v.x > vx0 && v.x < vx1 && v.y > vy0 && v.y < vy1;

    const edgePath = (e: E) => {
      ctx.moveTo(e.a.x, e.a.y);
      if (e.arc) ctx.arc(e.arc.cx, e.arc.cy, e.arc.r, e.arc.a0, e.arc.a1, e.arc.ccw);
      else ctx.lineTo(e.b.x, e.b.y);
    };
    const lw = Math.max(10, 1.2 / s);
    ctx.lineCap = "round";
    const layers: [string, (e: E) => boolean, number][] = [
      [C.edge, (e) => !(alloc.has(e.a.n.id) && alloc.has(e.b.n.id)), lw],
      [C.alloc, (e) => alloc.has(e.a.n.id) && alloc.has(e.b.n.id) && !(added.has(e.a.n.id) || added.has(e.b.n.id)), lw * 1.6],
      [C.added, (e) => alloc.has(e.a.n.id) && alloc.has(e.b.n.id) && (added.has(e.a.n.id) || added.has(e.b.n.id)), lw * 1.6],
    ];
    for (const [color, pick, width] of layers) {
      ctx.beginPath();
      for (const e of geo.es) if ((inView(e.a) || inView(e.b)) && pick(e)) edgePath(e);
      ctx.strokeStyle = color;
      ctx.lineWidth = width;
      ctx.stroke();
    }

    const minR = 1.6 / s;
    for (const pass of [0, 1, 2]) {
      for (const v of geo.vs) {
        if (!inView(v)) continue;
        const isAdded = added.has(v.n.id);
        const isAlloc = alloc.has(v.n.id);
        if ((pass === 0 && isAlloc) || (pass === 1 && (!isAlloc || isAdded)) || (pass === 2 && !isAdded)) continue;
        const r = Math.max(v.r, minR);
        ctx.beginPath();
        if (v.n.k === 2) {
          // keystone: sekizgen
          for (let i = 0; i < 8; i++) {
            const a = (i / 8) * Math.PI * 2 + Math.PI / 8;
            ctx[i ? "lineTo" : "moveTo"](v.x + r * Math.cos(a), v.y + r * Math.sin(a));
          }
          ctx.closePath();
        } else if (v.n.k === 3) {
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
        ctx.strokeStyle = pass === 0 ? (v.n.k === 1 || v.n.k === 2 ? C.ringBig : C.ring) : pass === 1 ? C.allocRing : C.addedRing;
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

    // Yakınlaşınca alınmış notable/keystone adları
    if (s > 0.12) {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.font = "600 11px Inter Variable, Segoe UI, sans-serif";
      ctx.textAlign = "center";
      ctx.fillStyle = "#e8dfcf";
      ctx.shadowColor = "#000";
      ctx.shadowBlur = 3;
      for (const v of geo.vs) {
        if (!inView(v) || !(v.n.k === 1 || v.n.k === 2) || !alloc.has(v.n.id)) continue;
        ctx.fillText(v.n.name, v.x * s + tx, (v.y + v.r) * s + ty + 13);
      }
      ctx.shadowBlur = 0;
    }
  }

  // --- etkileşim ---
  let drag = $state<{ x: number; y: number; tx: number; ty: number; moved: boolean } | null>(null);

  function zoomAt(px: number, py: number, f: number) {
    const s = Math.min(1.2, Math.max(0.015, view.s * f));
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
    let best: V | null = null;
    let bd = Infinity;
    for (const v of geo.vs) {
      const d = Math.hypot(v.x - wx, v.y - wy);
      const lim = Math.max(v.r, 1.6 / view.s) + 6 / view.s;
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
    return () => {
      ro.disconnect();
      cancelAnimationFrame(raf);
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
    draw();
  });

  const kindLabel = (k: number) =>
    ["", $t("tree.notable"), $t("tree.keystone"), $t("tree.jewel"), "", $t("tree.start"), $t("tree.ascStart")][k] ?? "";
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

  {#if hover}
    <div
      class={["tip", { up: tip.y + 16 > h - 160 }]}
      style="left: {Math.min(tip.x + 16, w - 300)}px; top: {tip.y + 16 > h - 160 ? tip.y - 16 : tip.y + 16}px"
    >
      <div class="tn" lang="en">
        {hover.n.name}
        {#if kindLabel(hover.n.k)}<span class="tk">{kindLabel(hover.n.k)}</span>{/if}
      </div>
      {#each hover.n.stats ?? [] as line}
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
      radial-gradient(ellipse at center, rgba(201, 166, 94, 0.05), transparent 70%),
      var(--bg-1);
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
    color: #6fd39a;
  }
</style>
