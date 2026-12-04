<script>
  // Replay des deux tours en temps réel sur la portion choisie : les deux voitures partent
  // ensemble du début de la portion ; écart en temps et en distance au fil de la progression.
  import { valueAt, distAtTime, lapLength, sectorBounds } from '../lib/telemetry.js';

  let {
    a,
    b = null,
    sectorsMs = null,
    range = $bindable(null),
    cursor = $bindable(null),
    cars = $bindable(null),
    labelA = 'A',
    labelB = 'B',
  } = $props();

  const SPEEDS = [0.25, 0.5, 1, 2, 4];
  let speed = $state(1);
  let loop = $state(true);
  let playing = $state(false);
  let tau = $state(0);

  const L = $derived(a ? (b ? Math.min(lapLength(a), lapLength(b)) : lapLength(a)) : 1);
  const d0 = $derived(range ? range[0] : 0);
  const d1 = $derived(range ? Math.min(range[1], L) : L);
  const tA0 = $derived(a ? valueAt(a, 't', d0) : 0);
  const tB0 = $derived(b ? valueAt(b, 't', d0) : 0);
  const durA = $derived(a ? valueAt(a, 't', d1) - tA0 : 0);
  const durB = $derived(b ? valueAt(b, 't', d1) - tB0 : 0);
  const dur = $derived(Math.max(durA, durB, 1));
  const active = $derived(playing || tau > 0);

  const secs = $derived(sectorBounds(a, sectorsMs));
  const near = (x, y) => Math.abs(x - y) < 1;
  const current = $derived(!range ? 'lap' : secs.find((s) => near(s.from, d0) && near(s.to, d1))?.i ?? 'sel');

  // Position des voitures et écarts à l'instant tau.
  const snap = $derived.by(() => {
    if (!a) return null;
    const ta = Math.min(tau, durA);
    const dA = distAtTime(a, tA0 + ta);
    const dB = b ? distAtTime(b, tB0 + Math.min(tau, durB)) : null;
    // Écart au point où se trouve A : temps de A − temps de B depuis le début de la portion.
    const gapMs = b ? ta - (valueAt(b, 't', dA) - tB0) : null;
    return {
      dA,
      dB,
      gapMs,
      vA: valueAt(a, 'speed', dA),
      vB: b ? valueAt(b, 'speed', dB) : null,
      gA: Math.round(valueAt(a, 'gear', dA)),
      gB: b ? Math.round(valueAt(b, 'gear', dB)) : null,
    };
  });

  $effect(() => {
    const s = snap;
    cars = active && s ? { a: s.dA, b: s.dB, playing } : null;
    if (active && s) cursor = s.dA;
  });

  // Nouvelle portion ou nouveaux tours : retour au départ.
  $effect(() => {
    void d0;
    void d1;
    void a;
    void b;
    tau = 0;
  });

  $effect(() => {
    if (!playing) return;
    let last = performance.now();
    let raf = requestAnimationFrame(function frame(now) {
      const dt = Math.min(100, now - last);
      last = now;
      let next = tau + dt * speed;
      if (next >= dur + 700) {
        if (loop) next = 0;
        else {
          tau = dur;
          playing = false;
          return;
        }
      }
      tau = next;
      raf = requestAnimationFrame(frame);
    });
    return () => cancelAnimationFrame(raf);
  });

  function toggle() {
    if (!playing && tau >= dur) tau = 0;
    playing = !playing;
  }
  function stop() {
    playing = false;
    tau = 0;
    cursor = null;
  }
  function setPortion(p) {
    if (p === 'lap') range = null;
    else {
      const s = secs[p];
      range = [s.from, s.to];
    }
  }
  function onKey(e) {
    if (e.code !== 'Space' || e.repeat) return;
    const t = e.target;
    if (t instanceof HTMLElement && (t.isContentEditable || /^(INPUT|SELECT|TEXTAREA|BUTTON)$/.test(t.tagName))) return;
    e.preventDefault();
    toggle();
  }

  const fmtT = (ms) => (Math.max(0, ms) / 1000).toFixed(ms < 60000 ? 2 : 1).replace('.', ',');
  const fmtGap = (ms) => (ms > 0 ? '+' : ms < 0 ? '−' : '±') + (Math.abs(ms) / 1000).toFixed(3).replace('.', ',');
  const pct = $derived(`${(Math.min(tau, dur) / dur) * 100}%`);
  const shown = $derived(Math.min(tau, dur));
</script>

<svelte:window onkeydown={onKey} />

<div class="replay">
  <div class="row">
    <div class="transport">
      <button class="play" class:on={playing} onclick={toggle} title={playing ? 'Pause (espace)' : 'Lecture (espace)'} aria-label={playing ? 'Pause' : 'Lecture'}>
        {#if playing}
          <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><rect x="2.5" y="2" width="3" height="10" /><rect x="8.5" y="2" width="3" height="10" /></svg>
        {:else}
          <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M3.5 1.8 12 7l-8.5 5.2z" /></svg>
        {/if}
      </button>
      <button class="icon ghost" onclick={stop} disabled={!active} title="Arrêter et revenir au départ" aria-label="Arrêter">
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><rect x="1.5" y="1.5" width="9" height="9" /></svg>
      </button>
    </div>

    <input
      class="scrub"
      type="range"
      min="0"
      max={dur}
      step="10"
      value={shown}
      style="--p:{pct}"
      oninput={(e) => {
        playing = false;
        tau = +e.currentTarget.value;
      }}
      aria-label="Position du replay"
    />
    <span class="clock num">{fmtT(shown)}<span class="unit">/ {fmtT(dur)} s</span></span>

    <div class="seg speeds" role="group" aria-label="Vitesse du replay">
      {#each SPEEDS as s}
        <button class="sm" class:active={speed === s} onclick={() => (speed = s)}>×{String(s).replace('.', ',')}</button>
      {/each}
    </div>
  </div>

  <div class="row">
    <span class="lbl">Portion</span>
    <div class="seg" role="group" aria-label="Portion rejouée">
      <button class="sm" class:active={current === 'lap'} onclick={() => setPortion('lap')}>Tour</button>
      {#each secs as s}
        <button class="sm" class:active={current === s.i} onclick={() => setPortion(s.i)}>S{s.i + 1}</button>
      {/each}
      {#if current === 'sel'}
        <button class="sm active sel" title="Choisie sur le plan ou les traces">{Math.round(d0)}–{Math.round(d1)}<span class="unit">m</span></button>
      {/if}
    </div>
    <label class="chk"><input type="checkbox" bind:checked={loop} /> En boucle</label>

    {#if snap}
      <div class="live">
        {#if b}
          <span class="stat big" title="Temps de A − temps de B depuis le début de la portion, au point où se trouve A">
            <span class="k">Écart</span>
            <span class="v num" class:gain={snap.gapMs < -0.5} class:loss={snap.gapMs > 0.5}>{fmtGap(snap.gapMs)}<span class="unit">s</span></span>
          </span>
        {/if}
        <span class="stat">
          <span class="k"><span class="swatch a"></span>{labelA}</span>
          <span class="v num">{snap.vA.toFixed(0)}<span class="unit">km/h</span> <span class="gear">{snap.gA > 0 ? snap.gA : snap.gA === 0 ? 'N' : 'R'}</span></span>
        </span>
        {#if b}
          <span class="stat">
            <span class="k"><span class="swatch b"></span>{labelB}</span>
            <span class="v num">{snap.vB.toFixed(0)}<span class="unit">km/h</span> <span class="gear">{snap.gB > 0 ? snap.gB : snap.gB === 0 ? 'N' : 'R'}</span></span>
          </span>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .replay { display: flex; flex-direction: column; gap: 10px; padding: 12px 18px 14px; border-top: 1px solid var(--line); background: var(--panel); }
  .row { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .transport { display: inline-flex; gap: 4px; }
  .play { width: 40px; padding: 0; border-color: var(--accent); background: var(--accent-tint); }
  .play svg { fill: var(--accent-text); }
  .play.on { background: var(--accent); }
  .play.on svg { fill: var(--on-accent); }
  .play:hover:not(:disabled) { border-color: var(--accent); background: var(--accent-soft); }
  .play.on:hover:not(:disabled) { background: var(--accent-strong); }
  .icon svg { fill: currentColor; }
  .scrub { flex: 1; min-width: 160px; }
  .clock { font-size: 13px; color: var(--text); min-width: 118px; }
  .sel { font-family: var(--mono); letter-spacing: 0; }
  .speeds button { min-width: 44px; font-family: var(--mono); letter-spacing: 0; text-transform: none; }
  .live { margin-left: auto; display: flex; gap: 18px; align-items: center; }
  .stat { display: flex; flex-direction: column; gap: 1px; min-width: 84px; }
  .stat .k { font-family: var(--display); font-size: 11px; font-weight: 600; letter-spacing: 0.12em; text-transform: uppercase; color: var(--text-3); white-space: nowrap; }
  .stat .k .swatch { width: 10px; margin-right: 6px; }
  .stat .v { font-size: 14px; color: var(--text); white-space: nowrap; }
  .stat.big { min-width: 110px; }
  .stat.big .v { font-size: 20px; font-weight: 600; letter-spacing: -0.02em; }
  .v.gain { color: var(--accent-text); }
  .v.loss { color: var(--danger); }
  .gear { display: inline-block; margin-left: 6px; padding: 0 5px; font-size: 11px; background: var(--panel-3); color: var(--text-2); }
</style>
