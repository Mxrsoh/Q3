<script>
  import { app, backend, driverName, isMe, toast } from '../lib/state.svelte.js';
  import { standings, improvements, sessions } from '../lib/ranking.js';
  import { lapsOfEvent, eventStatus, STATUS_LABEL, contentStatus, conditionsChips, GRIP_PRESETS, ASSIST_LABEL, weatherLabel } from '../lib/events.js';
  import { lapTime, gap, sector, dateTime, remaining, trackLength, initials } from '../lib/format.js';
  import QuickPlay from './QuickPlay.svelte';
  import ContentState from './ContentState.svelte';
  import LapsTable from './LapsTable.svelte';
  import Title from './Title.svelte';

  let { ev } = $props();
  let tab = $state('classement');

  const laps = $derived(lapsOfEvent(app.laps, ev));
  const rows = $derived(standings(laps));
  const leader = $derived(rows.find((r) => r.position === 1));
  const second = $derived(rows.find((r) => r.position === 2));
  const me = $derived(rows.find((r) => isMe(r.driver_id)));
  const ranked = $derived(rows.filter((r) => r.position != null).length);
  const status = $derived(eventStatus(ev, app.now));
  const cs = $derived(contentStatus(ev, app.content));
  const nSect = $derived(Math.max(0, ...rows.map((r) => r.best?.sectors_ms?.length || 0)));
  const bestSect = $derived(Array.from({ length: nSect }, (_, i) => Math.min(...rows.map((r) => r.best_sectors[i] ?? Infinity))));
  const feed = $derived(improvements(laps, ev).reverse().slice(0, 6));
  const nonConform = $derived(laps.filter((l) => l.conform === false).length);
  const nChronos = $derived(sessions(laps).reduce((n, s) => n + Math.min(5, s.counted.length), 0));
  const champ = $derived(app.championships.find((c) => c.id === ev.championship_id));
  const c = $derived(ev.conditions);
  const multiCar = $derived(ev.cars.length > 1);
  const carName = (id) => ev.cars.find((x) => x.id === id)?.name ?? id;

  function compare(a, b) {
    app.compare = { a: a?.id ?? null, b: b?.id ?? null };
    app.page = 'telemetrie';
  }
  async function del() {
    if (!confirm(`Supprimer l'événement « ${ev.name} » ? Les tours restent enregistrés mais ne lui seront plus rattachés.`)) return;
    try {
      await backend.deleteEvent(ev.id);
      app.eventId = null;
      toast('Événement supprimé.');
    } catch (e) {
      toast(e.message, 'warn');
    }
  }
  const yes = (v) => (v ? 'Oui' : 'Non');
  const mult = (v) => (v === 0 ? 'Sans' : `× ${v}`);
</script>

<div class="crumb">
  <button class="back" onclick={() => (app.eventId = null)} title="Retour aux événements">←</button>
  <span class="tagx">Événement</span>
  <span class="path">Événements / {ev.name}</span>
  <span class="rule"></span>
</div>

<section class="head">
  <div class="title">
    <div class="row t1">
      <Title text={ev.name} />
      <span class="badge {status === 'en_cours' ? 'live' : ''}">
        {STATUS_LABEL[status]}{#if status !== 'terminee'}<span class="num rem">{remaining(Date.parse(status === 'en_cours' ? ev.ends_at : ev.starts_at) - app.now)}</span>{/if}
      </span>
      {#if champ}<span class="badge">{champ.name}</span>{/if}
    </div>
    <p class="sub">
      {[ev.track.name, trackLength(ev.track.length), ev.cars.map((x) => x.name).join(', ')].filter(Boolean).join(' · ')}
      <span class="num dates">{dateTime(ev.starts_at)} → {dateTime(ev.ends_at)}</span>
    </p>
  </div>
  <div class="actions">
    {#if isMe(ev.created_by)}
      <button onclick={() => (app.editing = { ev })}>Modifier</button>
      <button onclick={del}>Supprimer</button>
    {/if}
    <QuickPlay {ev} />
  </div>
</section>

<ContentState status={cs} />

<div class="conds">
  {#each conditionsChips(c) as s}<span class="cond"><span class="k">{s.k}</span><span class="v" class:off={!s.v}>{s.v ?? 'Off'}</span></span>{/each}
</div>

<div class="tabs">
  {#each [['classement', 'Classement', null], ['tours', 'Chronos', nChronos], ['conditions', 'Conditions', null]] as [id, label, n]}
    <button class="tab" class:on={tab === id} onclick={() => (tab = id)}>{label}{#if n}<span class="n">{n}</span>{/if}</button>
  {/each}
</div>

{#if tab === 'classement'}
  <div class="tiles">
    <div class="tile accent">
      <div class="k">Meilleur tour</div>
      <div class="v">{lapTime(leader?.best_ms)}</div>
    </div>
    <div class="tile">
      <div class="k">Écart P1 – P2</div>
      <div class="v">{#if leader && second?.best_ms}{gap(second.best_ms - leader.best_ms)}<span class="unit">s</span>{:else}—{/if}</div>
    </div>
    <div class="tile">
      <div class="k">Ma position</div>
      <div class="v">{me?.position ? `P${me.position}` : '—'}{#if me?.position}<span class="unit">/ {ranked}</span>{/if}</div>
    </div>
    <div class="tile">
      <div class="k">Non conformes</div>
      <div class="v" class:warn={nonConform}>{nonConform}</div>
    </div>
  </div>

  <section class="card">
    <header><h2>Classement</h2></header>
    {#if rows.length}
      <table>
        <thead>
          <tr>
            <th>Pos</th>
            <th>Pilote</th>
            {#if multiCar}<th>Voiture</th>{/if}
            <th class="r">Meilleur</th>
            <th class="r">2e meilleur</th>
            <th class="r">Écart</th>
            {#each Array(nSect) as _, i}<th class="r">S{i + 1}</th>{/each}
            <th class="r">Idéal</th>
            <th class="r">Tours</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each rows as r}
            <tr class:me={isMe(r.driver_id)}>
              <td><span class="pos" class:p1={r.position === 1}>{r.position ?? '—'}</span></td>
              <td>
                <span class="pilot">
                  <span class="av" class:a={isMe(r.driver_id)}>{initials(driverName(r.driver_id))}</span>
                  <span class="who">{driverName(r.driver_id)}</span>
                  {#if isMe(r.driver_id)}<span class="tag me">Moi</span>{/if}
                </span>
              </td>
              {#if multiCar}<td class="muted">{r.best ? carName(r.best.car) : '—'}</td>{/if}
              <td class="r strong">{lapTime(r.best_ms)}</td>
              <td class="r faint">{lapTime(r.second_ms)}</td>
              <td class="r">{r.position === 1 || r.best_ms == null ? '—' : gap(r.best_ms - leader.best_ms)}</td>
              {#each Array(nSect) as _, i}
                <td class="r" class:best={r.best_sectors[i] === bestSect[i] && isFinite(bestSect[i])}>{sector(r.best?.sectors_ms?.[i])}</td>
              {/each}
              <td class="r faint">{lapTime(r.ideal_ms)}</td>
              <td class="r faint">{r.valid_laps}/{r.total_laps}</td>
              <td class="r cmp">
                {#if r.best?.has_telemetry && leader?.best?.has_telemetry && r.driver_id !== leader.driver_id}
                  <button class="ghost sm" onclick={() => compare(r.best, leader.best)} title="Comparer la télémétrie au P1">Vs P1</button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="empty">Aucun tour pour l'instant.</p>
    {/if}
  </section>

  {#if feed.length}
    <section class="card">
      <header><h2>Progression</h2></header>
      <ul class="feed">
        {#each feed as it}
          <li>
            <span class="swatch {isMe(it.lap.driver_id) ? 'a' : 'b'}"></span>
            <span class="who">{driverName(it.lap.driver_id)}</span>
            <span class="num faint">T{it.lap.lap_number}</span>
            <span class="grow"></span>
            {#if it.leader}<span class="badge lead">En tête</span>{/if}
            {#if it.gain}<span class="num gain">{gap(-it.gain)}</span>{/if}
            <span class="num t">{lapTime(it.lap.lap_time_ms)}</span>
            <span class="num faint d">{dateTime(it.lap.recorded_at)}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{:else if tab === 'tours'}
  <section class="card">
    <LapsTable {laps} {multiCar} cars={ev.cars} />
  </section>
{:else}
  <section class="card cgrid">
    <div class="col">
      <h3>Session et piste</h3>
      <table class="kv">
        <tbody>
          <tr><td>Essais libres</td><td>{c.session_minutes} min</td></tr>
          <tr><td>Heure</td><td>{c.time} · × {c.time_mult}</td></tr>
          <tr><td>Météo</td><td>{weatherLabel(c.weather)}</td></tr>
          <tr><td>Air / piste</td><td>{c.ambient} °C / {c.road} °C</td></tr>
          <tr><td>Vent</td><td>{c.wind_max ? `${c.wind_min}–${c.wind_max} km/h · ${c.wind_dir}°` : 'Aucun'}</td></tr>
          <tr><td>Adhérence</td><td>{GRIP_PRESETS.find((g) => g.id === c.grip.preset)?.label ?? 'Personnalisée'} · {c.grip.start} %</td></tr>
          <tr><td>Évolution</td><td>+1 % / {c.grip.lap_gain} tours</td></tr>
          <tr><td>Hors-piste toléré</td><td>{c.allowed_tyres_out} roues</td></tr>
          <tr><td>Pénalités</td><td>{yes(c.penalties)}</td></tr>
        </tbody>
      </table>
    </div>
    <div class="col">
      <h3>Aides</h3>
      <table class="kv">
        <tbody>
          <tr><td>ABS</td><td>{ASSIST_LABEL[c.abs]}</td></tr>
          <tr><td>Antipatinage</td><td>{ASSIST_LABEL[c.tc]}</td></tr>
          <tr><td>Stabilité</td><td>{c.stability} %</td></tr>
          <tr><td>Embrayage auto</td><td>{yes(c.auto_clutch)}</td></tr>
          <tr><td>Boîte auto</td><td>{yes(c.auto_shifter)}</td></tr>
          <tr><td>Talon-pointe auto</td><td>{yes(c.auto_blip)}</td></tr>
          <tr><td>Trajectoire idéale</td><td>{yes(c.ideal_line)}</td></tr>
        </tbody>
      </table>
    </div>
    <div class="col">
      <h3>Voiture et réalisme</h3>
      <table class="kv">
        <tbody>
          <tr><td>Consommation</td><td>{mult(c.fuel_rate)}</td></tr>
          <tr><td>Usure des pneus</td><td>{mult(c.tyre_wear)}</td></tr>
          <tr><td>Dégâts mécaniques</td><td>{c.damage} %</td></tr>
          <tr><td>Couvertures</td><td>{yes(c.tyre_blankets)}</td></tr>
          <tr><td>Dégâts visuels</td><td>{yes(c.visual_damage)}</td></tr>
          <tr><td>Aspiration</td><td>× {c.slipstream}</td></tr>
          <tr><td>Setup</td><td>Libre</td></tr>
        </tbody>
      </table>
    </div>
  </section>
{/if}

<style>
  .crumb { margin-bottom: -4px; }
  .head { display: flex; justify-content: space-between; align-items: flex-end; gap: 24px; flex-wrap: wrap; }
  .title { min-width: 0; }
  .t1 { gap: 16px; flex-wrap: wrap; }
  .t1 .badge { font-size: 13px; padding: 4px 10px; }
  .rem { font-weight: 500; letter-spacing: 0; margin-left: 4px; }
  .sub { margin-top: 10px; font-size: 14px; color: var(--text-2); display: flex; gap: 18px; flex-wrap: wrap; }
  .dates { font-size: 12px; color: var(--text-3); align-self: center; }
  .actions { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; justify-content: flex-end; }
  .actions > button { min-height: 40px; padding: 6px 18px; }
  .tabs { margin-top: 4px; }
  .tile .v.warn { color: var(--warn); }
  .cmp { width: 1%; padding-top: 0; padding-bottom: 0; }
  .feed { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .feed li { display: flex; align-items: center; gap: 12px; padding: 12px 18px; border-bottom: 1px solid var(--line-2); font-size: 13px; }
  .feed li:last-child { border-bottom: none; }
  .feed .t { font-size: 14px; font-weight: 600; min-width: 84px; text-align: right; }
  .feed .d { font-size: 12px; min-width: 100px; text-align: right; }
  .cgrid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .col { padding: 18px 0 8px; min-width: 0; }
  .col + .col { border-left: 1px solid var(--line); }
  .col h3 { padding: 0 18px 8px; }
  .kv td { padding: 8px 18px; white-space: normal; font-size: 13px; }
  .kv td:first-child { color: var(--text-3); width: 46%; }
  .kv td:last-child { font-family: var(--mono); font-size: 12.5px; }
  @media (max-width: 1100px) {
    .cgrid { grid-template-columns: minmax(0, 1fr); }
    .col + .col { border-left: none; border-top: 1px solid var(--line); }
  }
</style>
