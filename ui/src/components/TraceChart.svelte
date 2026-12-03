<script>
  // Traces superposées de deux tours, panneaux empilés sur un axe de distance commun.
  // Survol : curseur partagé avec le plan du circuit. Glisser ou molette : zoom. Double-clic : tout le tour.
  import { valueAt, visibleIndices, ticks, lapLength } from '../lib/telemetry.js';

  let { a, b = null, delta = null, cursor = $bindable(null), range = $bindable(null), labelA = 'A', labelB = 'B' } = $props();

  const PANELS = [
    { key: 'delta', label: 'Écart A − B', unit: 's', h: 84, sym: true, fmt: (v) => (v >= 0 ? '+' : '−') + Math.abs(v).toFixed(3) },
    { key: 'speed', label: 'Vitesse', unit: 'km/h', h: 150, fmt: (v) => v.toFixed(1) },
    { key: 'gas', label: 'Gaz', unit: '%', h: 62, dom: [0, 100], fmt: (v) => v.toFixed(0) },
    { key: 'brake', label: 'Frein', unit: '%', h: 62, dom: [0, 100], fmt: (v) => v.toFixed(0) },
    { key: 'steer', label: 'Volant', unit: '%', h: 76, sym: true, fmt: (v) => v.toFixed(0) },
    { key: 'gear', label: 'Rapport', unit: '', h: 56, step: true, fmt: (v) => Math.round(v).toString() },
  ];
  const ML = 54;
  const MR = 12;
  const HEAD = 18;
  const GAP = 10;
  const AXIS = 24;

  let width = $state(900);
  let drag = $state(null);

  const L = $derived(a ? lapLength(a) : 1);
  const d0 = $derived(range ? range[0] : 0);
  const d1 = $derived(range ? range[1] : L);
  const plotW = $derived(Math.max(100, width - ML - MR));
  const x = (d) => ML + ((d - d0) / (d1 - d0)) * plotW;
  const xinv = (px) => d0 + ((px - ML) / plotW) * (d1 - d0);

  // Positions verticales des panneaux.
  const layout = $derived.by(() => {
    let y = 0;
    return PANELS.filter((p) => p.key !== 'delta' || (b && delta)).map((p) => {
      const top = y + HEAD;
      y = top + p.h + GAP;
      return { ...p, top };
    });
  });
  const height = $derived((layout.at(-1)?.top ?? 0) + (layout.at(-1)?.h ?? 0) + AXIS);

  function series(tel, key) {
    if (key === 'delta') return { dist: tel.dist, values: delta.map((v) => v / 1000), step_m: tel.step_m };
    return { dist: tel.dist, values: tel[key], step_m: tel.step_m };
  }

  function domain(p) {
    if (p.dom) return p.dom;
    const vals = [];
    for (const tel of [a, b].filter(Boolean)) {
      if (p.key === 'delta' && tel !== a) continue;
      const s = series(tel, p.key);
      for (const i of visibleIndices(tel, d0, d1, 400)) vals.push(s.values[i]);
    }
    let lo = Math.min(...vals);
    let hi = Math.max(...vals);
    if (p.sym) {
      const m = Math.max(Math.abs(lo), Math.abs(hi), p.key === 'delta' ? 0.05 : 5);
      return [-m * 1.1, m * 1.1];
    }
    if (p.step) return [Math.max(0, lo - 0.5), hi + 0.5];
    const pad = (hi - lo) * 0.08 || 1;
    return [lo - pad, hi + pad];
  }

  function path(tel, p, dom) {
    const s = series(tel, p.key);
    const y = (v) => p.top + p.h - ((v - dom[0]) / (dom[1] - dom[0])) * p.h;
    let dstr = '';
    let prevY = null;
    for (const i of visibleIndices(tel, d0, d1, plotW * 1.5)) {
      const px = x(s.dist[i]).toFixed(1);
      const py = y(s.values[i]).toFixed(1);
      if (!dstr) dstr = `M${px},${py}`;
      else if (p.step && prevY !== py) dstr += `H${px}V${py}`;
      else dstr += `L${px},${py}`;
      prevY = py;
    }
    return dstr;
  }

  const drawn = $derived.by(() => {
    if (!a) return [];
    return layout.map((p) => {
      const dom = domain(p);
      const yv = (v) => p.top + p.h - ((v - dom[0]) / (dom[1] - dom[0])) * p.h;
      const tk = p.step ? ticks(Math.ceil(dom[0]), Math.floor(dom[1]), 3) : ticks(dom[0], dom[1], 3);
      return {
        ...p,
        dom,
        yv,
        ticks: tk.filter((t) => t >= dom[0] && t <= dom[1]),
        pa: path(a, p, dom),
        pb: b && p.key !== 'delta' ? path(b, p, dom) : null,
      };
    });
  });
  const xticks = $derived(ticks(d0, d1, Math.max(4, Math.floor(plotW / 110))));

  function readout(p) {
    if (cursor == null) return null;
    if (p.key === 'delta') return { a: p.fmt(valueAt({ ...a, delta }, 'delta', cursor) / 1000) };
    return { a: p.fmt(valueAt(a, p.key, cursor)), b: b ? p.fmt(valueAt(b, p.key, cursor)) : null };
  }

  function localX(e) {
    const r = e.currentTarget.getBoundingClientRect();
    return e.clientX - r.left;
  }
  function onMove(e) {
    const px = localX(e);
    if (px < ML || px > ML + plotW) return;
    cursor = Math.max(0, Math.min(L, xinv(px)));
    if (drag) drag = { ...drag, x1: px };
  }
  function onDown(e) {
    const px = localX(e);
    drag = { x0: px, x1: px };
  }
  function onUp() {
    if (drag && Math.abs(drag.x1 - drag.x0) > 8) {
      const lo = Math.max(0, xinv(Math.min(drag.x0, drag.x1)));
      const hi = Math.min(L, xinv(Math.max(drag.x0, drag.x1)));
      if (hi - lo > 20) range = [lo, hi];
    }
    drag = null;
  }

  // Molette : zoom centré sur le point sous le curseur, qui reste fixe à l'écran.
  const MIN_SPAN = 20;
  function onWheel(e) {
    const px = localX(e);
    if (px < ML || px > ML + plotW || !e.deltaY) return;
    e.preventDefault();
    const unit = e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 400 : 1;
    const factor = Math.exp(Math.max(-1, Math.min(1, e.deltaY * unit * 0.0015)));
    const span = d1 - d0;
    const next = Math.max(MIN_SPAN, Math.min(L, span * factor));
    if (next >= L) {
      range = null;
      return;
    }
    const anchor = xinv(px);
    let lo = anchor - ((anchor - d0) / span) * next;
    lo = Math.max(0, Math.min(L - next, lo));
    range = [lo, lo + next];
  }
  function wheel(node) {
    node.addEventListener('wheel', onWheel, { passive: false });
    return () => node.removeEventListener('wheel', onWheel);
  }
</script>

<div class="chart" bind:clientWidth={width}>
  {#if a}
    <svg class="root" {width} {height} role="img" aria-label="Traces de télémétrie">
      {#each drawn as p}
        <!-- En-tête du panneau : nom et unité à gauche, valeurs au curseur à droite. -->
        <text class="plabel" x={ML} y={p.top - 6}>{p.label}{#if p.unit}<tspan class="punit" dx="5">{p.unit}</tspan>{/if}</text>
        {#if readout(p)}
          {@const r = readout(p)}
          <text class="pread" x={ML + plotW} y={p.top - 6} text-anchor="end">
            {#if p.key === 'delta'}<tspan class="va">{r.a}</tspan><tspan class="punit" dx="3">s</tspan>{:else}
              <tspan class="punit">{labelA}</tspan><tspan class="va" dx="5">{r.a}</tspan>
              {#if r.b != null}<tspan class="punit" dx="14">{labelB}</tspan><tspan class="vb" dx="5">{r.b}</tspan>{/if}
              {#if p.unit}<tspan class="punit" dx="4">{p.unit}</tspan>{/if}
            {/if}
          </text>
        {/if}
        <rect class="frame" x={ML} y={p.top} width={plotW} height={p.h} />
        {#each p.ticks as t}
          <line class="grid" x1={ML} x2={ML + plotW} y1={p.yv(t)} y2={p.yv(t)} />
          <text class="ytick" x={ML - 6} y={p.yv(t) + 3.5} text-anchor="end">{p.key === 'delta' ? (t > 0 ? '+' : '') + t.toFixed(2) : t}</text>
        {/each}
        {#if p.sym}<line class="zero" x1={ML} x2={ML + plotW} y1={p.yv(0)} y2={p.yv(0)} />{/if}
        <svg class="clip" x={ML} y={p.top} width={plotW} height={p.h} viewBox="{ML} {p.top} {plotW} {p.h}">
          {#if p.pb}<path class="lb" d={p.pb} />{/if}
          <path class="la" d={p.pa} />
        </svg>
      {/each}

      <!-- Axe des distances -->
      {#each xticks as t}
        <line class="grid" x1={x(t)} x2={x(t)} y1={drawn[0]?.top ?? 0} y2={height - AXIS} />
        <text class="xtick" class:hidden={cursor != null && Math.abs(x(t) - x(cursor)) < 44} x={x(t)} y={height - 8} text-anchor="middle">{t >= 1000 ? (t / 1000).toFixed(t % 1000 ? 1 : 0).replace('.', ',') + ' km' : t + ' m'}</text>
      {/each}

      {#if cursor != null && cursor >= d0 && cursor <= d1}
        <line class="cursor" x1={x(cursor)} x2={x(cursor)} y1={drawn[0]?.top ?? 0} y2={height - AXIS} />
        <text class="xtick cur" x={x(cursor)} y={height - 8} text-anchor="middle">{Math.round(cursor)} m</text>
      {/if}
      {#if drag && Math.abs(drag.x1 - drag.x0) > 2}
        <rect class="brush" x={Math.min(drag.x0, drag.x1)} y={drawn[0]?.top ?? 0} width={Math.abs(drag.x1 - drag.x0)} height={height - AXIS - (drawn[0]?.top ?? 0)} />
      {/if}
      <rect
        role="presentation"
        class="hit"
        x="0"
        y="0"
        {width}
        height={height - AXIS}
        onpointermove={onMove}
        onpointerdown={onDown}
        onpointerup={onUp}
        onpointerleave={() => {
          cursor = null;
          drag = null;
        }}
        ondblclick={() => (range = null)}
        {@attach wheel}
      />
    </svg>
  {/if}
</div>

<style>
  .chart { width: 100%; user-select: none; }
  .root { display: block; overflow: visible; }
  .clip { overflow: hidden; }
  .frame { fill: none; stroke: var(--line); stroke-width: 1; }
  .grid { stroke: var(--grid); stroke-width: 1; }
  .zero { stroke: var(--text-3); stroke-width: 1; stroke-dasharray: 3 3; }
  .la { fill: none; stroke: var(--accent); stroke-width: 1.6; stroke-linejoin: round; }
  .lb { fill: none; stroke: var(--series-b); stroke-width: 1.4; stroke-linejoin: round; }
  .plabel { font-family: var(--display); font-size: 12px; font-weight: 600; letter-spacing: 0.12em; text-transform: uppercase; fill: var(--text-2); }
  .punit { font-family: var(--font); font-size: 11px; font-weight: 400; letter-spacing: 0; text-transform: none; fill: var(--text-3); }
  .pread { font-family: var(--mono); font-size: 11.5px; }
  .va { fill: var(--accent-text); font-weight: 600; }
  .vb { fill: var(--text); font-weight: 600; }
  .ytick, .xtick { font-family: var(--mono); font-size: 10.5px; fill: var(--text-3); }
  .xtick.cur { fill: var(--text); font-weight: 600; }
  .hidden { visibility: hidden; }
  .cursor { stroke: var(--text-2); stroke-width: 1; }
  .brush { fill: var(--accent-tint); stroke: var(--accent); stroke-width: 1; }
  .hit { fill: transparent; cursor: crosshair; }
  text { font-variant-numeric: tabular-nums; }
</style>
