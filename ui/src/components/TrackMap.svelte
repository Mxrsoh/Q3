<script>
  // Plan du circuit à l'échelle : piste avec sa largeur (ligne d'IA du jeu), trajectoires des
  // deux tours, mini-secteurs colorés par le pilote le plus rapide, voitures du replay.
  // Molette : zoom centré sur le pointeur. Glisser : déplacer. Clic : zoomer sur le mini-secteur.
  import { untrack } from 'svelte';
  import { valueAt, lapLength, trackBand, bandIndex } from '../lib/telemetry.js';

  let {
    a,
    b = null,
    outline = null,
    sectors = [],
    range = null,
    cursor = $bindable(null),
    cars = null,
    follow = false,
    layers = { sectors: true, lines: true },
    onpick = null,
    labelA = 'A',
    labelB = 'B',
  } = $props();

  let W = $state(800);
  let H = $state(560);
  let view = $state(null); // { k: px par m, cx, cy : centre du monde à l'écran }
  let manual = $state(false);
  let drag = $state(null);
  let svgEl = $state(null);

  const band = $derived(a ? trackBand(outline, a) : null);

  // ----- Géométrie (coordonnées du monde, dessinées sous une transformation) -----
  // Bande d'un seul tenant (bord gauche à l'aller, bord droit au retour) : pas de coutures
  // visibles entre morceaux quand le remplissage est translucide.
  function strip(i0, i1) {
    const B = band;
    const lo = Math.max(0, i0);
    const hi = Math.min(B.d.length - 1, i1);
    if (hi <= lo) return '';
    let s = '';
    for (let i = lo; i <= hi; i++) s += (i === lo ? 'M' : 'L') + B.lx[i].toFixed(1) + ',' + B.lz[i].toFixed(1);
    for (let i = hi; i >= lo; i--) s += 'L' + B.rx[i].toFixed(1) + ',' + B.rz[i].toFixed(1);
    return s + 'Z';
  }
  function centre(i0, i1) {
    const B = band;
    let s = '';
    for (let i = Math.max(0, i0); i <= Math.min(B.d.length - 1, i1); i++) s += (s ? 'L' : 'M') + B.cx[i].toFixed(1) + ',' + B.cz[i].toFixed(1);
    return s;
  }
  function edge(xs, zs) {
    return xs.map((x, i) => (i ? 'L' : 'M') + x.toFixed(1) + ',' + zs[i].toFixed(1)).join('');
  }
  function line(tel, d0 = 0, d1 = lapLength(tel)) {
    let s = '';
    const i0 = Math.max(0, Math.floor(d0 / tel.step_m));
    const i1 = Math.min(tel.dist.length - 1, Math.ceil(d1 / tel.step_m));
    for (let i = i0; i <= i1; i++) s += (s ? 'L' : 'M') + tel.x[i] + ',' + tel.z[i];
    return s;
  }

  // Surface par tronçons de ~150 m : un repli du bord intérieur (épingle) reste local.
  const surface = $derived.by(() => {
    if (!band) return '';
    let s = '';
    for (let i = 0; i < band.d.length - 1; i += 50) s += strip(i, i + 51);
    return s;
  });
  const edges = $derived(band ? [edge(band.lx, band.lz), edge(band.rx, band.rz)] : []);
  const tints = $derived(
    band && sectors.length
      ? sectors.map((s) => {
          const i0 = bandIndex(band, s.d0);
          const i1 = bandIndex(band, s.d1);
          return { ...s, d: strip(i0, i1), c: centre(i0, i1) };
        })
      : [],
  );
  const lineA = $derived(a ? line(a) : '');
  const lineB = $derived(b ? line(b) : '');
  const hiA = $derived(a && range ? line(a, range[0], range[1]) : '');
  const hiB = $derived(b && range ? line(b, range[0], range[1]) : '');
  const startLine = $derived(band ? { x1: band.lx[0], y1: band.lz[0], x2: band.rx[0], y2: band.rz[0] } : null);

  // ----- Cadrage -----
  function bbox(i0, i1) {
    const B = band;
    let x0 = Infinity, x1 = -Infinity, z0 = Infinity, z1 = -Infinity;
    for (let i = i0; i <= i1; i++) {
      for (const [x, z] of [[B.lx[i], B.lz[i]], [B.rx[i], B.rz[i]]]) {
        if (x < x0) x0 = x;
        if (x > x1) x1 = x;
        if (z < z0) z0 = z;
        if (z > z1) z1 = z;
      }
    }
    return { x0, x1, z0, z1 };
  }
  function fitTo(bb, pad = 36, minSpan = 0) {
    const bw = Math.max(minSpan, bb.x1 - bb.x0);
    const bh = Math.max(minSpan, bb.z1 - bb.z0);
    const k = Math.min((W - 2 * pad) / (bw || 1), (H - 2 * pad - 24) / (bh || 1));
    return { k, cx: (bb.x0 + bb.x1) / 2, cy: (bb.z0 + bb.z1) / 2 - 12 / k };
  }
  const fullFit = $derived(band && W > 0 && H > 0 ? fitTo(bbox(0, band.d.length - 1)) : null);
  const rangeFit = $derived(
    band && range && W > 0 ? fitTo(bbox(bandIndex(band, range[0]), bandIndex(band, range[1])), 48, 90) : null,
  );

  export function reset() {
    manual = false;
    view = rangeFit ?? fullFit;
  }
  // Recadre quand les données, la sélection ou la taille changent (sauf zoom manuel en cours
  // et sans nouvelle sélection).
  let lastKey = '';
  $effect(() => {
    const key = `${a?.dist.length}|${outline?.x?.length}|${range?.[0]}|${range?.[1]}`;
    const target = rangeFit ?? fullFit;
    if (!target) return;
    untrack(() => {
      if (key !== lastKey || !manual || !view) {
        lastKey = key;
        manual = false;
        view = target;
      }
    });
  });

  // Piste plus fine que ~12 px à l'écran : mini-secteurs dessinés en trait sur l'axe.
  const meanWidth = $derived(band ? band.wl.reduce((x, y) => x + y, 0) / band.wl.length + band.wr.reduce((x, y) => x + y, 0) / band.wr.length : 12);
  const kMin = $derived(fullFit ? fullFit.k * 0.6 : 0.01);
  const kMax = 40;
  const v = $derived(view ?? fullFit);
  const tx = $derived(v ? W / 2 - v.cx * v.k : 0);
  const ty = $derived(v ? H / 2 - v.cy * v.k : 0);
  const thin = $derived(v ? v.k * meanWidth < 12 : false);
  const sx = (x) => tx + x * v.k;
  const sy = (z) => ty + z * v.k;
  const toWorld = (px, py) => ({ x: (px - tx) / v.k, z: (py - ty) / v.k });

  export function zoomBy(f, px = W / 2, py = H / 2) {
    if (!v) return;
    const k = Math.max(kMin, Math.min(kMax, v.k * f));
    const w = toWorld(px, py);
    manual = true;
    view = { k, cx: w.x - (px - W / 2) / k, cy: w.z - (py - H / 2) / k };
  }

  // ----- Caméra qui suit les voitures du replay -----
  $effect(() => {
    const ca = cars?.a;
    const cb = cars?.b;
    if (!follow || ca == null || !a) return;
    const pts = [[valueAt(a, 'x', ca), valueAt(a, 'z', ca)]];
    if (cb != null && b) pts.push([valueAt(b, 'x', cb), valueAt(b, 'z', cb)]);
    const mx = pts.reduce((s, p) => s + p[0], 0) / pts.length;
    const mz = pts.reduce((s, p) => s + p[1], 0) / pts.length;
    untrack(() => {
      const cur = view ?? fullFit;
      if (!cur) return;
      // Zoom minimal pour voir la largeur de piste quand on suit.
      const k = Math.max(cur.k, fullFit ? fullFit.k * 3.5 : cur.k);
      const s = 0.18;
      view = { k: cur.k + (k - cur.k) * s, cx: cur.cx + (mx - cur.cx) * s, cy: cur.cy + (mz - cur.cy) * s };
      manual = true;
    });
  });

  // ----- Pointeur -----
  function local(e) {
    const r = svgEl.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }
  function nearestDist(px, py) {
    const w = toWorld(px, py);
    let best = -1;
    let be = Infinity;
    for (let i = 0; i < a.x.length; i++) {
      const e = (a.x[i] - w.x) ** 2 + (a.z[i] - w.z) ** 2;
      if (e < be) {
        be = e;
        best = i;
      }
    }
    // Tolérance : 28 px à l'écran ou la demi-largeur de piste.
    const tol = Math.max(28 / v.k, 9);
    return best >= 0 && Math.sqrt(be) <= tol ? a.dist[best] : null;
  }
  function onDown(e) {
    if (e.button !== 0) return;
    const [px, py] = local(e);
    drag = { px, py, cx: v.cx, cy: v.cy, moved: false };
    svgEl.setPointerCapture(e.pointerId);
  }
  function onMove(e) {
    const [px, py] = local(e);
    if (drag) {
      const dx = px - drag.px;
      const dy = py - drag.py;
      if (!drag.moved && Math.hypot(dx, dy) > 4) drag.moved = true;
      if (drag.moved) {
        manual = true;
        view = { k: v.k, cx: drag.cx - dx / v.k, cy: drag.cy - dy / v.k };
        return;
      }
    }
    if (!cars?.playing) cursor = nearestDist(px, py);
  }
  function onUp(e) {
    const d = drag;
    drag = null;
    if (svgEl.hasPointerCapture?.(e.pointerId)) svgEl.releasePointerCapture(e.pointerId);
    if (!d || d.moved) return;
    const [px, py] = local(e);
    const dist = nearestDist(px, py);
    if (dist == null) return;
    const s = sectors.find((m) => dist >= m.d0 && dist < m.d1);
    if (s) onpick?.(s);
    else if (!sectors.length) onpick?.({ d0: Math.max(0, dist - 120), d1: Math.min(lapLength(a), dist + 120) });
  }
  function onWheel(e) {
    if (!e.deltaY || !v) return;
    e.preventDefault();
    const [px, py] = local(e);
    const unit = e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 400 : 1;
    zoomBy(Math.exp(-Math.max(-1, Math.min(1, e.deltaY * unit * 0.0018))), px, py);
  }
  function wheel(node) {
    node.addEventListener('wheel', onWheel, { passive: false });
    return () => node.removeEventListener('wheel', onWheel);
  }

  // ----- Repères à l'écran (taille fixe) -----
  const hoverSector = $derived(cursor != null ? sectors.find((m) => cursor >= m.d0 && cursor < m.d1) : null);
  const at = (tel, d) => (tel && d != null ? { x: sx(valueAt(tel, 'x', d)), y: sy(valueAt(tel, 'z', d)) } : null);
  const carA = $derived(v && cars?.a != null ? at(a, cars.a) : null);
  const carB = $derived(v && cars?.b != null ? at(b, cars.b) : null);
  const hovA = $derived(v && cursor != null && !cars?.playing ? at(a, cursor) : null);
  const hovB = $derived(v && cursor != null && !cars?.playing ? at(b, cursor) : null);
  const gapM = $derived(carA && carB ? cars.a - cars.b : null);

  // Écart latéral entre les deux trajectoires au point survolé.
  const lateral = $derived.by(() => {
    if (cursor == null || !b) return null;
    return Math.hypot(valueAt(a, 'x', cursor) - valueAt(b, 'x', cursor), valueAt(a, 'z', cursor) - valueAt(b, 'z', cursor));
  });

  const scale = $derived.by(() => {
    if (!v) return null;
    const target = 120 / v.k;
    const m = [5, 10, 20, 25, 50, 100, 200, 250, 500, 1000].reduce((best, x) => (Math.abs(x - target) < Math.abs(best - target) ? x : best), 100);
    return { m, px: m * v.k };
  });
</script>

<div class="map" bind:clientWidth={W} bind:clientHeight={H}>
  {#if band && v}
    <svg
      bind:this={svgEl}
      width={W}
      height={H}
      role="img"
      aria-label="Plan du circuit"
      class:grab={!!drag}
      onpointerdown={onDown}
      onpointermove={onMove}
      onpointerup={onUp}
      onpointercancel={() => (drag = null)}
      onpointerleave={() => {
        if (!drag && !cars?.playing) cursor = null;
      }}
      ondblclick={reset}
      {@attach wheel}
    >
      <g transform="translate({tx.toFixed(2)},{ty.toFixed(2)}) scale({v.k})">
        <path class="surface" d={surface} />
        {#if layers.sectors}
          {#each tints as t}
            {#if thin}
              <path class="stripe" class:wa={t.diff < 0} class:hov={hoverSector?.i === t.i} d={t.c} />
            {:else}
              <path class="tint" class:wa={t.diff < 0} class:hov={hoverSector?.i === t.i} d={t.d} />
            {/if}
          {/each}
        {/if}
        {#each edges as e}<path class="edge" d={e} />{/each}
        {#if startLine}
          <line class="sf" x1={startLine.x1} y1={startLine.y1} x2={startLine.x2} y2={startLine.y2} />
        {/if}
        {#if layers.lines}
          {#if lineB}<path class="lb" class:dim={!!range} d={lineB} />{/if}
          <path class="la" class:dim={!!range} d={lineA} />
          {#if hiB}<path class="lb hi" d={hiB} />{/if}
          {#if hiA}<path class="la hi" d={hiA} />{/if}
        {/if}
      </g>

      {#if hovB}<circle class="hov b" cx={hovB.x} cy={hovB.y} r="4" />{/if}
      {#if hovA}<circle class="hov a" cx={hovA.x} cy={hovA.y} r="4" />{/if}

      {#if carA && carB}<line class="link" x1={carA.x} y1={carA.y} x2={carB.x} y2={carB.y} />{/if}
      {#if carB}
        <g class="car b" transform="translate({carB.x},{carB.y})">
          <circle r="7" />
          <text x="11" y="17">{labelB}</text>
        </g>
      {/if}
      {#if carA}
        <g class="car a" transform="translate({carA.x},{carA.y})">
          <circle r="7" />
          <text x="11" y="-6">{labelA}</text>
        </g>
      {/if}

      {#if scale}
        <g class="scale" transform="translate(16,{H - 16})">
          <line x1="0" x2={scale.px} y1="0" y2="0" />
          <line x1="0" x2="0" y1="-4" y2="4" />
          <line x1={scale.px} x2={scale.px} y1="-4" y2="4" />
          <text x={scale.px + 8} y="4">{scale.m} m</text>
        </g>
      {/if}
    </svg>

    <div class="hud">
      {#if band.estimated}
        <span class="note" title="Circuit introuvable dans le dossier d'Assetto Corsa de ce PC : largeur type de 12 m autour du tour A.">Largeur de piste estimée</span>
      {/if}
      {#if cursor != null && !cars?.playing}
        <span class="read">
          <span class="num">{Math.round(cursor)}<span class="unit">m</span></span>
          {#if lateral != null}<span class="sep"></span><span title="Distance entre les deux trajectoires à ce point">Écart de trajectoire <span class="num">{lateral.toFixed(1).replace('.', ',')}</span><span class="unit">m</span></span>{/if}
          {#if hoverSector}<span class="sep"></span><span>MS {hoverSector.i + 1} · <span class:gain={hoverSector.diff < 0}>{hoverSector.diff < 0 ? labelA : labelB}</span> <span class="num">{(Math.abs(hoverSector.diff) / 1000).toFixed(3).replace('.', ',')}</span><span class="unit">s</span></span>{/if}
        </span>
      {/if}
      {#if gapM != null}
        <span class="read"><span class:gain={gapM > 0}>{gapM >= 0 ? labelA : labelB}</span> devant de <span class="num">{Math.abs(gapM).toFixed(1).replace('.', ',')}</span><span class="unit">m</span></span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .map { position: relative; width: 100%; height: 100%; overflow: hidden; user-select: none; touch-action: none; }
  svg { display: block; cursor: crosshair; }
  svg.grab { cursor: grabbing; }
  .surface { fill: var(--panel-3); stroke: var(--panel-3); stroke-width: 0.6; vector-effect: non-scaling-stroke; }
  .stripe { fill: none; stroke: var(--series-b); stroke-width: 4; opacity: 0.55; vector-effect: non-scaling-stroke; }
  .stripe.wa { stroke: var(--accent); opacity: 0.8; }
  .stripe.hov { stroke-width: 7; opacity: 1; }
  .tint { fill: color-mix(in srgb, var(--series-b) 16%, transparent); }
  .tint.wa { fill: color-mix(in srgb, var(--accent) 22%, transparent); }
  .tint.hov { fill: color-mix(in srgb, var(--series-b) 34%, transparent); }
  .tint.wa.hov { fill: color-mix(in srgb, var(--accent) 42%, transparent); }
  .edge { fill: none; stroke: var(--text-3); stroke-width: 1; vector-effect: non-scaling-stroke; opacity: 0.7; }
  .sf { stroke: var(--text); stroke-width: 2.5; vector-effect: non-scaling-stroke; }
  .la, .lb { fill: none; stroke-linejoin: round; stroke-linecap: round; vector-effect: non-scaling-stroke; }
  .la { stroke: var(--accent); stroke-width: 1.8; }
  .lb { stroke: var(--series-b); stroke-width: 1.5; }
  .la.dim, .lb.dim { opacity: 0.3; }
  .la.hi { stroke-width: 2.4; }
  .lb.hi { stroke-width: 2; }
  .hov { stroke: var(--panel); stroke-width: 2; }
  .hov.a { fill: var(--accent); }
  .hov.b { fill: var(--series-b); }
  .link { stroke: var(--text-2); stroke-width: 1; stroke-dasharray: 3 3; }
  .car circle { stroke: var(--panel); stroke-width: 2.5; }
  .car.a circle { fill: var(--accent); }
  .car.b circle { fill: var(--series-b); }
  .car text { font-family: var(--display); font-weight: 700; font-size: 12px; letter-spacing: 0.06em; text-transform: uppercase; paint-order: stroke; stroke: var(--panel); stroke-width: 3px; }
  .car.a text { fill: var(--accent-text); }
  .car.b text { fill: var(--text); }
  .scale line { stroke: var(--text-3); stroke-width: 1; }
  .scale text { font-family: var(--mono); font-size: 10.5px; fill: var(--text-3); }
  .hud { position: absolute; top: 12px; left: 14px; right: 14px; display: flex; flex-wrap: wrap; gap: 8px; pointer-events: none; }
  .hud > span { background: color-mix(in srgb, var(--panel) 88%, transparent); border: 1px solid var(--line); padding: 4px 10px; font-size: 12px; color: var(--text-2); display: inline-flex; align-items: center; gap: 8px; }
  .hud .note { color: var(--warn); border-color: var(--warn-tint); pointer-events: auto; cursor: help; }
  .hud .num { color: var(--text); font-family: var(--mono); }
  .hud .sep { width: 1px; height: 12px; background: var(--line); }
  .gain { color: var(--accent-text); }
</style>
