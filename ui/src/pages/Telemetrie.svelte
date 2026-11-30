<script>
  import { app, backend, driverName, isMe } from '../lib/state.svelte.js';
  import { counts } from '../lib/ranking.js';
  import { lapsOfEvent, eventStatus } from '../lib/events.js';
  import { lapTime, gap, combo, comboKey, dateTime } from '../lib/format.js';
  import { deltaSeries, miniSectors, brakingZones, lapLength } from '../lib/telemetry.js';
  import TraceChart from '../components/TraceChart.svelte';
  import TrackMap from '../components/TrackMap.svelte';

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
    const note = l.source === 'simulation' ? ' (simulé)' : !l.valid ? ' (invalide)' : '';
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

<div class="row bar">
  {#if evs.length}
    <select class="evsel" value={evId ?? ''} onchange={(e) => setEvent(e.currentTarget.value)} aria-label="Événement">
      {#each evs as x}<option value={x.e.id}>{x.e.name}</option>{/each}
    </select>
  {/if}
  <span class="swatch a"></span>
  <select value={app.compare.a ?? ''} onchange={(e) => setA(e.currentTarget.value)}>
    {#each withTel as l (l.id)}<option value={l.id}>{lapOption(l)}</option>{/each}
  </select>
  <button class="ghost" onclick={swap} disabled={!lapB} title="Inverser A et B">⇄</button>
  <span class="swatch b"></span>
  <select value={app.compare.b ?? ''} onchange={(e) => (app.compare = { ...app.compare, b: e.currentTarget.value || null })}>
    <option value="">Aucun (tour seul)</option>
    {#each candidatesB as l (l.id)}<option value={l.id}>{lapOption(l)}</option>{/each}
  </select>
  <div class="grow"></div>
  {#if range}<button onclick={() => (range = null)}>Tour complet</button>{/if}
</div>

{#if !evs.length && !loose.length}
  <section class="card"><p class="empty">Aucun tour avec télémétrie pour l'instant. Roulez un tour lancé complet : il apparaîtra ici.</p></section>
{:else if err}
  <div class="alert">{err}</div>
{:else if lapA && telA}
  <div class="tiles">
    <div class="tile accent">
      <div class="k">Tour A · {labelA}</div>
      <div class="v">{lapTime(lapA.lap_time_ms)}</div>
      <div class="s">{combo(lapA.car, lapA.track, lapA.layout)}</div>
    </div>
    <div class="tile">
      <div class="k">Tour B · {lapB ? labelB : '—'}</div>
      <div class="v">{lapB ? lapTime(lapB.lap_time_ms) : '—'}</div>
      <div class="s">{lapB ? dateTime(lapB.recorded_at) : 'Choisissez un tour à comparer'}</div>
    </div>
    <div class="tile">
      <div class="k">Écart A − B</div>
      <div class="v">{lapB ? gap(lapA.lap_time_ms - lapB.lap_time_ms) : '—'}<span class="unit">s</span></div>
      <div class="s">{lapB ? (lapA.lap_time_ms <= lapB.lap_time_ms ? `${labelA} devant` : `${labelB} devant`) : ''}</div>
    </div>
    <div class="tile">
      <div class="k">Mini-secteurs gagnés par A</div>
      <div class="v">{lapB ? wonA : '—'}<span class="unit">/ {minis.length || 25}</span></div>
      <div class="s">V max {[telA, telB].filter(Boolean).map((t) => vmax(t).toFixed(0)).join(' / ')} km/h</div>
    </div>
  </div>

  <div class="grid2">
    <section class="card traces">
      <header>
        <h2>Traces</h2>
        <span class="faint small">Glisser pour zoomer · double-clic pour revenir au tour complet</span>
      </header>
      <TraceChart a={telA} b={telB} {delta} bind:cursor bind:range {labelA} {labelB} />
      <div class="legend">
        <span><span class="swatch a"></span>{labelA}</span>
        {#if lapB}<span><span class="swatch b"></span>{labelB}</span>{/if}
        {#if lapB}<span class="faint">Écart &gt; 0 : A en retard sur B à cette distance</span>{/if}
      </div>
    </section>

    <div class="side">
      <section class="card">
        <header>
          <h2>Plan</h2>
          {#if lapB}<span class="faint small">Couleur : plus rapide sur le mini-secteur</span>{/if}
        </header>
        <TrackMap a={telA} sectors={lapB ? minis : []} bind:cursor onpick={(p) => zoomTo(p.d0, p.d1)} {labelA} {labelB} />
        {#if lapB}
          <div class="legend">
            <span><span class="swatch a"></span>{labelA}</span>
            <span><span class="swatch b"></span>{labelB}</span>
          </div>
        {/if}
      </section>

      {#if lapB && zones.length}
        <section class="card">
          <header><h2>Freinages</h2><span class="faint small">Cliquer pour zoomer</span></header>
          <table class="zones">
            <thead>
              <tr><th>N°</th><th class="r">Point A</th><th class="r">Écart pt.</th><th class="r">V min A / B</th><th class="r">Bilan A</th></tr>
            </thead>
            <tbody>
              {#each zones as z}
                <tr class="click" onclick={() => zoomTo(z.from, z.to)}>
                  <td>{z.n}</td>
                  <td class="r">{Math.round(z.brakeA)}<span class="unit">m</span></td>
                  <td class="r">
                    {#if z.brakeB != null}{z.brakeA - z.brakeB > 0 ? '+' : z.brakeA - z.brakeB < 0 ? '−' : ''}{Math.abs(Math.round(z.brakeA - z.brakeB))}<span class="unit">m</span>{:else}—{/if}
                  </td>
                  <td class="r">{z.vminA.toFixed(0)} / {z.vminB.toFixed(0)}<span class="unit">km/h</span></td>
                  <td class="r" class:gain={z.diff < -5}>{gap(z.diff)}<span class="unit">s</span></td>
                </tr>
              {/each}
            </tbody>
          </table>
          <p class="faint small foot">Écart pt. &gt; 0 : A freine plus tard que B. Bilan : temps de A − temps de B, du freinage à la remise des gaz.</p>
        </section>
      {/if}
    </div>
  </div>
{:else if loading}
  <p class="faint">Chargement de la télémétrie…</p>
{/if}

<style>
  .bar { flex-wrap: wrap; }
  .bar select { min-width: 300px; }
  .bar .evsel { min-width: 200px; }
  .small { font-size: 12px; }
  .grid2 { display: grid; grid-template-columns: minmax(0, 1fr) 380px; gap: 16px; align-items: start; }
  .side { display: flex; flex-direction: column; gap: 16px; }
  .legend { display: flex; gap: 18px; font-size: 12px; color: var(--text-2); margin-top: 10px; flex-wrap: wrap; }
  .zones td, .zones th { padding: 5px 6px; }
  .zones .click { cursor: pointer; }
  .zones .click:hover td { background: var(--panel-2); }
  td.gain { color: var(--accent); }
  .foot { margin-top: 8px; line-height: 1.35; white-space: normal; }
  @media (max-width: 1250px) {
    .grid2 { grid-template-columns: minmax(0, 1fr); }
  }
</style>
