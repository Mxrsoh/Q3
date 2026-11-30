<script>
  import { app, backend, driverName, isMe, toast } from '../lib/state.svelte.js';
  import { standings, improvements } from '../lib/ranking.js';
  import { lapsOfEvent, eventStatus, STATUS_LABEL, contentStatus, conditionsSummary, GRIP_PRESETS, ASSIST_LABEL, weatherLabel } from '../lib/events.js';
  import { lapTime, gap, sector, dateTime, remaining, trackLength } from '../lib/format.js';
  import QuickPlay from './QuickPlay.svelte';
  import ContentState from './ContentState.svelte';
  import LapsTable from './LapsTable.svelte';

  let { ev } = $props();
  let tab = $state('classement');

  const laps = $derived(lapsOfEvent(app.laps, ev));
  const rows = $derived(standings(laps));
  const leader = $derived(rows.find((r) => r.position === 1));
  const second = $derived(rows.find((r) => r.position === 2));
  const me = $derived(rows.find((r) => isMe(r.driver_id)));
  const status = $derived(eventStatus(ev, app.now));
  const cs = $derived(contentStatus(ev, app.content));
  const nSect = $derived(Math.max(0, ...rows.map((r) => r.best?.sectors_ms?.length || 0)));
  const bestSect = $derived(Array.from({ length: nSect }, (_, i) => Math.min(...rows.map((r) => r.best_sectors[i] ?? Infinity))));
  const feed = $derived(improvements(laps, ev).reverse().slice(0, 6));
  const nonConform = $derived(laps.filter((l) => l.conform === false).length);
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
  const mult = (v) => (v === 0 ? 'Sans' : `× ${v}${v === 1 ? ' (réaliste)' : ''}`);
</script>

<div class="row nav">
  <button class="ghost" onclick={() => (app.eventId = null)}>← Événements</button>
</div>

<section class="head">
  <div class="title">
    <div class="row">
      <h1>{ev.name}</h1>
      <span class="badge {status === 'en_cours' ? 'live' : ''}">{STATUS_LABEL[status]}</span>
      {#if champ}<span class="chip">{champ.name}</span>{/if}
    </div>
    <p class="muted sub">{[ev.track.name, trackLength(ev.track.length), ev.cars.map((x) => x.name).join(', ')].filter(Boolean).join(' · ')}</p>
    <p class="faint sub">
      {dateTime(ev.starts_at)} → {dateTime(ev.ends_at)}
      {#if status === 'en_cours'} · clôture dans {remaining(Date.parse(ev.ends_at) - app.now)}{:else if status === 'a_venir'} · ouverture dans {remaining(Date.parse(ev.starts_at) - app.now)}{/if}
      · créé par {driverName(ev.created_by)}
    </p>
  </div>
  <div class="actions">
    <QuickPlay {ev} />
    {#if isMe(ev.created_by)}
      <button class="ghost" onclick={() => (app.editing = { ev })}>Modifier</button>
      <button class="ghost" onclick={del}>Supprimer</button>
    {/if}
  </div>
</section>

<ContentState status={cs} />

<div class="conds">
  {#each conditionsSummary(c) as s}<span class="chip">{s}</span>{/each}
</div>

<div class="tabs">
  {#each [['classement', 'Classement'], ['tours', 'Chronos'], ['conditions', 'Conditions']] as [id, label]}
    <button class="tab" class:on={tab === id} onclick={() => (tab = id)}>{label}</button>
  {/each}
</div>

{#if tab === 'classement'}
  <div class="tiles">
    <div class="tile accent">
      <div class="k">Meilleur tour</div>
      <div class="v">{lapTime(leader?.best_ms)}</div>
      <div class="s">{leader ? driverName(leader.driver_id) + (multiCar ? ` · ${carName(leader.best.car)}` : '') : 'Aucun tour retenu'}</div>
    </div>
    <div class="tile">
      <div class="k">Écart P1 – P2</div>
      <div class="v">{#if leader && second?.best_ms}{gap(second.best_ms - leader.best_ms)}<span class="unit">s</span>{:else}—{/if}</div>
      <div class="s">{second ? `${driverName(second.driver_id)} en P2` : 'En attente de l’autre pilote'}</div>
    </div>
    <div class="tile">
      <div class="k">Ma position</div>
      <div class="v">{me?.position ? `P${me.position}` : '—'}</div>
      <div class="s">{me?.best_ms ? `${lapTime(me.best_ms)} · ${me.valid_laps} tour${me.valid_laps > 1 ? 's' : ''} retenu${me.valid_laps > 1 ? 's' : ''}` : 'Pas encore de tour retenu'}</div>
    </div>
    <div class="tile">
      <div class="k">Tours non conformes</div>
      <div class="v">{nonConform}</div>
      <div class="s">{nonConform ? 'Conditions différentes de l’événement' : 'Conditions respectées'}</div>
    </div>
  </div>

  <section class="card">
    <header>
      <h2>Classement</h2>
      <span class="faint small">Tours lancés, valides et conformes · départage au 2e meilleur tour</span>
    </header>
    {#if rows.length}
      <table>
        <thead>
          <tr>
            <th>Pos.</th>
            <th>Pilote</th>
            {#if multiCar}<th>Voiture</th>{/if}
            <th class="r">Meilleur tour</th>
            <th class="r">Écart</th>
            {#each Array(nSect) as _, i}<th class="r">S{i + 1}</th>{/each}
            <th class="r">2e tour</th>
            <th class="r">Tour idéal</th>
            <th class="r">Retenus</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each rows as r}
            <tr>
              <td>{r.position ?? '—'}</td>
              <td><span class="swatch {isMe(r.driver_id) ? 'a' : 'b'}"></span>{driverName(r.driver_id)}{#if isMe(r.driver_id)}<span class="faint small you">(vous)</span>{/if}</td>
              {#if multiCar}<td class="muted">{r.best ? carName(r.best.car) : '—'}</td>{/if}
              <td class="r strong">{lapTime(r.best_ms)}</td>
              <td class="r">{r.position === 1 || r.best_ms == null ? '' : gap(r.best_ms - leader.best_ms)}</td>
              {#each Array(nSect) as _, i}
                <td class="r" class:best={r.best_sectors[i] === bestSect[i] && isFinite(bestSect[i])}>{sector(r.best?.sectors_ms?.[i])}</td>
              {/each}
              <td class="r muted">{lapTime(r.second_ms)}</td>
              <td class="r muted">{lapTime(r.ideal_ms)}</td>
              <td class="r">{r.valid_laps}<span class="unit">/ {r.total_laps}</span></td>
              <td class="r">
                {#if r.best?.has_telemetry && leader?.best?.has_telemetry && r.driver_id !== leader.driver_id}
                  <button class="ghost" onclick={() => compare(r.best, leader.best)}>Comparer au P1</button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="faint small foot">Secteur surligné : meilleur temps de l'événement sur ce secteur. Colonnes S : secteurs du meilleur tour.</p>
    {:else}
      <p class="empty">Aucun tour pour l'instant. Lancez une session avec Quick Play.</p>
    {/if}
  </section>

  {#if feed.length}
    <section class="card">
      <header><h2>Progression</h2></header>
      <ul class="feed">
        {#each feed as it}
          <li>
            <span class="swatch {isMe(it.lap.driver_id) ? 'a' : 'b'}"></span>
            <span class="strong">{driverName(it.lap.driver_id)}</span>
            {#if it.first}<span class="muted">premier tour retenu en</span>{:else}<span class="muted">améliore en</span>{/if}
            <span class="strong num">{lapTime(it.lap.lap_time_ms)}</span>
            {#if it.gain}<span class="muted num">({gap(-it.gain)} s)</span>{/if}
            {#if it.leader}<span class="badge lead">Prend la tête</span>{/if}
            <span class="grow"></span>
            <span class="faint">{dateTime(it.lap.recorded_at)}</span>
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
  <div class="cgrid">
    <section class="card">
      <header><h2>Session et piste</h2></header>
      <table class="kv">
        <tbody>
          <tr><td>Session</td><td>Essais libres · {c.session_minutes}<span class="unit">min</span> · départ aux stands</td></tr>
          <tr><td>Heure</td><td>{c.time} · temps × {c.time_mult}</td></tr>
          <tr><td>Météo</td><td>{weatherLabel(c.weather)}</td></tr>
          <tr><td>Températures</td><td>Air {c.ambient}<span class="unit">°C</span> · piste {c.road}<span class="unit">°C</span></td></tr>
          <tr><td>Vent</td><td>{c.wind_max ? `${c.wind_min}–${c.wind_max} km/h · ${c.wind_dir}°` : 'Aucun'}</td></tr>
          <tr><td>Adhérence</td><td>{GRIP_PRESETS.find((g) => g.id === c.grip.preset)?.label ?? 'Personnalisée'} · départ {c.grip.start}<span class="unit">%</span> · +1 % tous les {c.grip.lap_gain} tours</td></tr>
          <tr><td>Limites de piste</td><td>{c.allowed_tyres_out} roues hors piste tolérées · pénalités {c.penalties ? 'actives' : 'coupées'}</td></tr>
        </tbody>
      </table>
    </section>
    <section class="card">
      <header><h2>Aides</h2></header>
      <table class="kv">
        <tbody>
          <tr><td>ABS</td><td>{ASSIST_LABEL[c.abs]}</td></tr>
          <tr><td>Antipatinage</td><td>{ASSIST_LABEL[c.tc]}</td></tr>
          <tr><td>Contrôle de stabilité</td><td>{c.stability}<span class="unit">%</span></td></tr>
          <tr><td>Embrayage auto</td><td>{yes(c.auto_clutch)}</td></tr>
          <tr><td>Boîte auto</td><td>{yes(c.auto_shifter)}</td></tr>
          <tr><td>Talon-pointe auto</td><td>{yes(c.auto_blip)}</td></tr>
          <tr><td>Trajectoire idéale</td><td>{yes(c.ideal_line)}</td></tr>
        </tbody>
      </table>
    </section>
    <section class="card">
      <header><h2>Voiture et réalisme</h2></header>
      <table class="kv">
        <tbody>
          <tr><td>Consommation</td><td>{mult(c.fuel_rate)}</td></tr>
          <tr><td>Usure des pneus</td><td>{mult(c.tyre_wear)}</td></tr>
          <tr><td>Dégâts mécaniques</td><td>{c.damage}<span class="unit">%</span></td></tr>
          <tr><td>Couvertures chauffantes</td><td>{yes(c.tyre_blankets)}</td></tr>
          <tr><td>Dégâts visuels</td><td>{yes(c.visual_damage)}</td></tr>
          <tr><td>Aspiration</td><td>× {c.slipstream}</td></tr>
          <tr><td>Setup</td><td>Libre</td></tr>
        </tbody>
      </table>
    </section>
  </div>
  <p class="faint small">Quick Play applique ces conditions. Pour une session lancée autrement (Content Manager), Q3 vérifie à chaque tour usure, consommation, dégâts, aides et températures.</p>
{/if}

<style>
  .nav { margin-bottom: -6px; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  .title h1 { font-size: 22px; }
  .sub { margin-top: 4px; font-size: 13px; }
  .actions { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; justify-content: flex-end; }
  .conds { display: flex; gap: 6px; flex-wrap: wrap; }
  .tabs { display: flex; gap: 2px; border-bottom: 1px solid var(--line); }
  .tab { border: none; border-bottom: 2px solid transparent; border-radius: 0; padding: 8px 14px; color: var(--text-2); font-weight: 500; margin-bottom: -1px; }
  .tab:hover { color: var(--text); }
  .tab.on { color: var(--accent); border-bottom-color: var(--accent); }
  .small { font-size: 12px; }
  .strong { font-weight: 500; }
  td.best { color: var(--accent); }
  .foot { margin-top: 10px; }
  .feed { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .feed li { display: flex; align-items: center; gap: 8px; padding: 7px 0; border-bottom: 1px solid var(--line-2); font-size: 13px; }
  .feed li:last-child { border-bottom: none; }
  .cgrid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; align-items: start; }
  .kv td { padding: 6px 4px; white-space: normal; }
  .kv td:first-child { color: var(--text-3); width: 44%; }
</style>
