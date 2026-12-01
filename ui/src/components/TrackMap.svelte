<script>
  // Plan du circuit tracé depuis les coordonnées du tour A, coloré par mini-secteur selon
  // le pilote le plus rapide. Échelle et ligne de départ indiquées.
  import { valueAt } from '../lib/telemetry.js';

  let { a, sectors = [], cursor = $bindable(null), onpick = null, labelA = 'A', labelB = 'B' } = $props();

  const W = 420;
  const H = 320;
  const PAD = 22;

  const fit = $derived.by(() => {
    if (!a) return null;
    const xs = a.x;
    const zs = a.z;
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const minZ = Math.min(...zs);
    const maxZ = Math.max(...zs);
    const k = Math.min((W - 2 * PAD) / (maxX - minX || 1), (H - 2 * PAD - 18) / (maxZ - minZ || 1));
    const ox = (W - (maxX - minX) * k) / 2;
    const oy = (H - 18 - (maxZ - minZ) * k) / 2;
    return { k, px: (v) => ox + (v - minX) * k, py: (v) => oy + (v - minZ) * k };
  });

  function seg(d0, d1) {
    const f = fit;
    let s = '';
    for (let d = d0; d <= d1; d += Math.max(2, (d1 - d0) / 60)) {
      const X = f.px(valueAt(a, 'x', d)).toFixed(1);
      const Y = f.py(valueAt(a, 'z', d)).toFixed(1);
      s += (s ? 'L' : 'M') + X + ',' + Y;
    }
    const X = f.px(valueAt(a, 'x', d1)).toFixed(1);
    const Y = f.py(valueAt(a, 'z', d1)).toFixed(1);
    return s + 'L' + X + ',' + Y;
  }

  const full = $derived(fit ? seg(0, a.dist[a.dist.length - 1]) : '');
  const parts = $derived(fit ? sectors.map((s) => ({ ...s, d: seg(s.d0, s.d1) })) : []);

  // Barre d'échelle : longueur « ronde » d'environ 1/5 de la largeur.
  const scale = $derived.by(() => {
    if (!fit) return null;
    const target = (W / 5) / fit.k;
    const m = [50, 100, 200, 250, 500, 1000].reduce((best, v) => (Math.abs(v - target) < Math.abs(best - target) ? v : best), 100);
    return { m, px: m * fit.k };
  });

  // Ligne de départ : petit trait perpendiculaire à la trajectoire.
  const sf = $derived.by(() => {
    if (!fit) return null;
    const x0 = fit.px(a.x[0]);
    const y0 = fit.py(a.z[0]);
    const x1 = fit.px(a.x[3]);
    const y1 = fit.py(a.z[3]);
    const len = Math.hypot(x1 - x0, y1 - y0) || 1;
    const nx = -(y1 - y0) / len;
    const ny = (x1 - x0) / len;
    // Libellé placé hors de la piste : au-dessus si la ligne est dans la moitié haute.
    const ly = y0 < H / 2 ? Math.min(y0, y0 + ny * 9, y0 - ny * 9) - 8 : Math.max(y0, y0 + ny * 9, y0 - ny * 9) + 16;
    return { x0, y0, x1: x0 + nx * 9, y1: y0 + ny * 9, x2: x0 - nx * 9, y2: y0 - ny * 9, lx: x0 + 6, ly: Math.max(11, ly) };
  });

  const dot = $derived(fit && cursor != null ? { x: fit.px(valueAt(a, 'x', cursor)), y: fit.py(valueAt(a, 'z', cursor)) } : null);
</script>

{#if fit}
  <svg viewBox="0 0 {W} {H}" role="img" aria-label="Plan du circuit">
    <path class="base" d={full} />
    {#each parts as p}
      <path
        role="presentation"
        class="seg"
        class:wa={p.diff < 0}
        d={p.d}
        onpointerenter={() => (cursor = (p.d0 + p.d1) / 2)}
        onclick={() => onpick?.(p)}
      >
        <title>Mini-secteur {p.i + 1} · {p.diff < 0 ? labelA : labelB} plus rapide de {Math.abs(p.diff / 1000).toFixed(3)} s</title>
      </path>
    {/each}
    {#if sf}
      <line class="sf" x1={sf.x1} y1={sf.y1} x2={sf.x2} y2={sf.y2} />
      <text class="lbl" x={sf.lx} y={sf.ly}>DÉPART</text>
    {/if}
    {#if dot}<circle class="dot" cx={dot.x} cy={dot.y} r="4.5" />{/if}
    {#if scale}
      <g transform="translate({PAD},{H - 12})">
        <line class="sc" x1="0" x2={scale.px} y1="0" y2="0" />
        <line class="sc" x1="0" x2="0" y1="-4" y2="4" />
        <line class="sc" x1={scale.px} x2={scale.px} y1="-4" y2="4" />
        <text class="lbl" x={scale.px + 6} y="4">{scale.m} m</text>
      </g>
    {/if}
  </svg>
{/if}

<style>
  svg { width: 100%; height: auto; display: block; }
  .base { fill: none; stroke: var(--panel-3); stroke-width: 10; stroke-linecap: round; stroke-linejoin: round; }
  .seg { fill: none; stroke: var(--series-b); stroke-width: 3; stroke-linecap: butt; cursor: pointer; }
  .seg.wa { stroke: var(--accent); }
  .seg:hover { stroke-width: 5; }
  .sf { stroke: var(--text); stroke-width: 2; }
  .dot { fill: var(--text); stroke: var(--panel); stroke-width: 2; }
  .sc { stroke: var(--text-3); stroke-width: 1; }
  .lbl { font-size: 10.5px; fill: var(--text-3); font-family: var(--mono); }
</style>
