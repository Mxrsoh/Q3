<script>
  import { untrack } from 'svelte';
  import { app, backend, driverName, isMe } from '../lib/state.svelte.js';
  import { counts, whyNot } from '../lib/ranking.js';
  import { lapsOfEvent, eventStatus } from '../lib/events.js';
  import { lapTime, gap, comboKey, dateTime } from '../lib/format.js';
  import { deltaSeries, miniSectors, brakingZones, lapLength } from '../lib/telemetry.js';
  import TraceChart from '../components/TraceChart.svelte';
  import TrackMap from '../components/TrackMap.svelte';
  import ReplayBar from '../components/ReplayBar.svelte';
  import PageHead from '../components/PageHead.svelte';

  // Événements ayant des tours avec télémétrie ; tours triés du plus rapide au plus lent.
  const evs = $derived(
    app.events
      .map((e) => ({ e, laps: lapsOfEvent(app.laps, e).filter((l) => l.has_telemetry).sort((x, y) => x.lap_time_ms - y.lap_time_ms) }))
      .filter((x) => x.laps.length),
  );
  const loose = $derived(app.laps.filter((l) => l.has_telemetry && !evs.some((x) => x.laps.some((y) => y.id === l.id))));
  let evId = $state(app.eventId);

  // Événement par défaut : celui du tour A demandé, sinon l'événement ouvert, sinon le plus récent en cours.
  $effect(() => {
    if (app.compare.a) {
      const owner = evs.find((x) => x.laps.some((l) => l.id === app.compare.a));
      if (owner && owner.e.id !== evId) evId = owner.e.id;
      return;
    }
    if (!evs.length) return;
    const cur = evs.find((x) => x.e.id === evId) ?? evs.find((x) => eventStatus(x.e, app.now) === 'en_cours') ?? evs[0];
    evId = cur.e.id;
    const ok = cur.laps.filter(counts);
    const mine = ok.find((l) => isMe(l.driver_id)) ?? ok[0] ?? cur.laps[0];
    const other = ok.find((l) => l.driver_id !== mine?.driver_id) ?? cur.laps.find((l) => l.id !== mine?.id);
    app.compare = { a: mine?.id ?? null, b: other?.id ?? null };
  });

  const pool = $derived(evs.find((x) => x.e.id === evId)?.laps ?? loose);
  const withTel = $derived(pool);
  const lapA = $derived(app.laps.find((l) => l.id === app.compare.a) ?? null);
  const lapB = $derived(app.laps.find((l) => l.id === app.compare.b) ?? null);
  const candidatesB = $derived(lapA ? pool.filter((l) => comboKey(l) === comboKey(lapA) && l.id !== lapA.id) : []);
  function setEvent(id) {
    evId = id;
    app.compare = { a: null, b: null };
  }

  let telA = $state(null);
  let telB = $state(null);
  let loading = $state(false);
  let err = $state(null);
  let cursor = $state(null);
  let range = $state(null);
  let outline = $state(null);
  let cars = $state(null);
  let follow = $state(false);
  let layers = $state({ sectors: true, lines: true });
  let map = $state(null);

  $effect(() => {
    const la = lapA;
    const lb = lapB;
    loading = true;
    err = null;
    range = null;
    Promise.all([la ? backend.telemetry(la) : null, lb ? backend.telemetry(lb) : null])
      .then(([ta, tb]) => {
        telA = ta;
        telB = tb;
        if (la && !ta) err = 'Télémétrie du tour A introuvable.';
      })
      .catch((e) => (err = e.message))
      .finally(() => (loading = false));
  });

  // Plan du circuit (ligne d'IA du jeu installé sur ce PC).
  const trackKey = $derived(lapA ? `${lapA.track}/${lapA.layout || ''}` : '');
  $effect(() => {
    if (!trackKey) return;
    const la = untrack(() => lapA);
    outline = null;
    if (la && backend.trackOutline) backend.trackOutline(la).then((o) => (outline = o)).catch(() => (outline = null));
  });

  const delta = $derived(telA && telB ? deltaSeries(telA, telB) : null);
  const minis = $derived(telA && telB ? miniSectors(telA, telB, 25) : []);
  const zones = $derived(telA && telB ? brakingZones(telA, telB) : []);
  const wonA = $derived(minis.filter((m) => m.diff < 0).length);
  const nameA = $derived(lapA ? driverName(lapA.driver_id) : 'A');
  const nameB = $derived(lapB ? driverName(lapB.driver_id) : 'B');
  const labelA = $derived(lapA && lapB && lapA.driver_id === lapB.driver_id ? `${nameA} T${lapA.lap_number}` : nameA);
  const labelB = $derived(lapA && lapB && lapA.driver_id === lapB.driver_id ? `${nameB} T${lapB.lap_number}` : nameB);
  const vmax = (t) => (t ? Math.max(...t.speed) : null);

  function lapOption(l) {
    const why = whyNot(l);
    const note = why ? ` (${why.toLowerCase()})` : '';
    return `${driverName(l.driver_id)} · T${l.lap_number} · ${lapTime(l.lap_time_ms)}${note} · ${dateTime(l.recorded_at)}`;
  }
  function setA(id) {
    const nb = app.laps.find((l) => l.id === id);
    const keepB = lapB && nb && comboKey(lapB) === comboKey(nb) && lapB.id !== id;
    app.compare = { a: id, b: keepB ? lapB.id : null };
  }
  function swap() {
    app.compare = { a: app.compare.b, b: app.compare.a };
  }
  function zoomTo(from, to) {
    const L = lapLength(telA);
    const pad = (to - from) * 0.4;
    range = [Math.max(0, from - pad), Math.min(L, to + pad)];
  }
</script>

<PageHead title="Télémétrie">
  {#if range}<button class="sm" onclick={() => (range = null)}>Tour complet</button>{/if}
</PageHead>

<div class="bar">
  {#if evs.length}
    <select class="evsel" value={evId ?? ''} onchange={(e) => setEvent(e.currentTarget.value)} aria-label="Événement">
      {#each evs as x}<option value={x.e.id}>{x.e.name}</option>{/each}
    </select>
  {/if}
  <span class="pick"><span class="swatch a"></span>
    <select value={app.compare.a ?? ''} onchange={(e) => setA(e.currentTarget.value)} aria-label="Tour A">
      {#each withTel as l (l.id)}<option value={l.id}>{lapOption(l)}</option>{/each}
    </select>
  </span>
  <button class="icon" onclick={swap} disabled={!lapB} title="Inverser A et B">⇄</button>
  <span class="pick"><span class="swatch b"></span>
    <select value={app.compare.b ?? ''} onchange={(e) => (app.compare = { ...app.compare, b: e.currentTarget.value || null })} aria-label="Tour B">
      <option value="">Aucun (tour seul)</option>
      {#each candidatesB as l (l.id)}<option value={l.id}>{lapOption(l)}</option>{/each}
    </select>
  </span>
</div>

{#if !evs.length && !loose.length}
  <section class="card"><p class="empty">Aucun tour avec télémétrie.</p></section>
{:else if err}
  <div class="alert">{err}</div>
{:else if lapA && telA}
  <div class="tiles">
    <div class="tile accent">
      <div class="k">A · {labelA}</div>
      <div class="v">{lapTime(lapA.lap_time_ms)}</div>
    </div>
    <div class="tile">
      <div class="k">B · {lapB ? labelB : '—'}</div>
      <div class="v">{lapB ? lapTime(lapB.lap_time_ms) : '—'}</div>
    </div>
    <div class="tile">
      <div class="k">Écart A − B</div>
      <div class="v" class:gain={lapB && lapA.lap_time_ms < lapB.lap_time_ms}>{lapB ? gap(lapA.lap_time_ms - lapB.lap_time_ms) : '—'}<span class="unit">s</span></div>
    </div>
    <div class="tile">
      <div class="k">Mini-secteurs A</div>
      <div class="v">{lapB ? wonA : '—'}<span class="unit">/ {minis.length || 25}</span></div>
    </div>
  </div>

  <section class="card mapcard">
    <header>
      <h2>Circuit</h2>
      <div class="legend">
        <span><span class="swatch a"></span>{labelA}</span>
        {#if lapB}<span><span class="swatch b"></span>{labelB}</span>{/if}
      </div>
      <div class="tools">
        <div class="seg" role="group" aria-label="Calques">
          <button class="sm" class:active={layers.lines} onclick={() => (layers = { ...layers, lines: !layers.lines })}>Trajectoires</button>
          <button class="sm" class:active={layers.sectors} disabled={!lapB} onclick={() => (layers = { ...layers, sectors: !layers.sectors })}>Mini-secteurs</button>
        </div>
        <button class="sm" class:active={follow} onclick={() => (follow = !follow)} title="Pendant le replay, la vue suit les voitures">Suivre</button>
        <div class="seg" role="group" aria-label="Zoom">
          <button class="sm icon" onclick={() => map?.zoomBy(1 / 1.5)} title="Dézoomer" aria-label="Dézoomer">−</button>
          <button class="sm icon" onclick={() => map?.zoomBy(1.5)} title="Zoomer" aria-label="Zoomer">+</button>
          <button class="sm" onclick={() => map?.reset()} title="Recadrer (double-clic sur le plan)">Recadrer</button>
        </div>
      </div>
    </header>
    <div class="mapbox" title="Molette : zoom · glisser : déplacer · clic : zoomer sur le mini-secteur · double-clic : recadrer">
      <TrackMap
        bind:this={map}
        a={telA}
        b={telB}
        {outline}
        sectors={lapB ? minis : []}
        {range}
        bind:cursor
        {cars}
        {follow}
        {layers}
        onpick={(p) => zoomTo(p.d0, p.d1)}
        {labelA}
        {labelB}
      />
    </div>
    <ReplayBar a={telA} b={telB} sectorsMs={lapA.sectors_ms} bind:range bind:cursor bind:cars {labelA} {labelB} />
  </section>

  <div class="grid2" class:solo={!(lapB && zones.length)}>
    <section class="card">
      <header>
        <h2>Traces</h2>
        <div class="legend">
          <span><span class="swatch a"></span>{labelA}</span>
          {#if lapB}<span><span class="swatch b"></span>{labelB}</span>{/if}
          <span class="num">V max {[telA, telB].filter(Boolean).map((t) => vmax(t).toFixed(0)).join(' / ')}<span class="unit">km/h</span></span>
        </div>
      </header>
      <div class="in" title="Molette ou glisser pour zoomer · double-clic : tour complet">
        <TraceChart a={telA} b={telB} {delta} bind:cursor bind:range {labelA} {labelB} />
      </div>
    </section>

    {#if lapB && zones.length}
    <div class="side">
        <section class="card">
          <header><h2>Freinages</h2></header>
          <table class="zones">
            <thead>
              <tr><th>N°</th><th class="r" title="Point de freinage de A">Point A</th><th class="r" title="> 0 : A freine plus tard que B">Écart</th><th class="r">V min A/B</th><th class="r" title="Temps de A − temps de B, du freinage à la remise des gaz">Bilan</th></tr>
            </thead>
            <tbody>
              {#each zones as z}
                <tr class="click" onclick={() => zoomTo(z.from, z.to)} title="Zoomer sur ce freinage">
                  <td class="num">{z.n}</td>
                  <td class="r">{Math.round(z.brakeA)}<span class="unit">m</span></td>
                  <td class="r">
                    {#if z.brakeB != null}{z.brakeA - z.brakeB > 0 ? '+' : z.brakeA - z.brakeB < 0 ? '−' : ''}{Math.abs(Math.round(z.brakeA - z.brakeB))}<span class="unit">m</span>{:else}—{/if}
                  </td>
                  <td class="r">{z.vminA.toFixed(0)}/{z.vminB.toFixed(0)}</td>
                  <td class="r" class:gain={z.diff < -5}>{gap(z.diff)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
    </div>
    {/if}
  </div>
{:else if loading}
  <p class="faint">Chargement…</p>
{/if}

<style>
  .bar select { min-width: 300px; }
  .bar .evsel { min-width: 220px; }
  .pick { display: inline-flex; align-items: center; }
  .pick .swatch { width: 4px; height: 34px; margin-right: 0; }
  .grid2 { display: grid; grid-template-columns: minmax(0, 1fr) 400px; gap: 16px; align-items: start; }
  .grid2.solo { grid-template-columns: minmax(0, 1fr); }
  .mapcard { overflow: hidden; }
  .mapcard > header { flex-wrap: wrap; }
  .mapcard .legend { margin-right: auto; margin-left: 8px; }
  .tools { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .tools .icon { width: 30px; font-family: var(--mono); font-size: 15px; }
  .mapbox { height: clamp(420px, 64vh, 760px); background: var(--panel-2); background-image: linear-gradient(var(--bg-grid) 1px, transparent 1px), linear-gradient(90deg, var(--bg-grid) 1px, transparent 1px); background-size: 40px 40px; }
  .side { display: flex; flex-direction: column; gap: 16px; }
  .legend { display: flex; gap: 18px; font-size: 12px; color: var(--text-2); flex-wrap: wrap; align-items: center; }
  .legend .num { color: var(--text-3); }
  .zones td, .zones th { padding: 8px 10px; }
  .zones td:first-child, .zones th:first-child { padding-left: 18px; }
  .zones td:last-child, .zones th:last-child { padding-right: 18px; }
  .tile .v.gain { color: var(--accent-text); }
  @media (max-width: 1250px) {
    .grid2 { grid-template-columns: minmax(0, 1fr); }
  }
</style>
