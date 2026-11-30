<script>
  import { app, driverName, isMe, openEvent } from '../lib/state.svelte.js';
  import { standings, improvements } from '../lib/ranking.js';
  import { lapsOfEvent, eventStatus, contentStatus, conditionsSummary } from '../lib/events.js';
  import { lapTime, gap, dateTime, remaining } from '../lib/format.js';
  import QuickPlay from '../components/QuickPlay.svelte';

  const enriched = $derived(
    app.events.map((e) => {
      const laps = lapsOfEvent(app.laps, e);
      const st = standings(laps);
      return {
        e,
        laps,
        status: eventStatus(e, app.now),
        lead: st.find((r) => r.position === 1),
        second: st.find((r) => r.position === 2),
        me: st.find((r) => isMe(r.driver_id)),
        cs: contentStatus(e, app.content),
      };
    }),
  );
  const live = $derived(enriched.filter((x) => x.status === 'en_cours').sort((a, b) => (a.e.ends_at < b.e.ends_at ? -1 : 1)));
  const upcoming = $derived(enriched.filter((x) => x.status === 'a_venir').sort((a, b) => (a.e.starts_at < b.e.starts_at ? -1 : 1)).slice(0, 4));
  const feed = $derived(
    enriched
      .flatMap((x) => improvements(x.laps, x.e))
      .sort((a, b) => (a.lap.recorded_at < b.lap.recorded_at ? 1 : -1))
      .slice(0, 8),
  );
</script>

<section>
  <div class="row sh">
    <h2>En cours</h2>
    <div class="grow"></div>
    <button class="ghost" onclick={() => ((app.page = 'evenements'), (app.eventId = null))}>Tous les événements</button>
    <button class="cta" onclick={() => ((app.page = 'evenements'), (app.eventId = null), (app.editing = {}))}><span class="plus">+</span>Nouvel événement</button>
  </div>
  {#if live.length}
    <div class="cards">
      {#each live as x (x.e.id)}
        <article class="card ev">
          <button class="open" onclick={() => openEvent(x.e.id)}>
            <div class="row">
              <h3 class="name">{x.e.name}</h3>
              <span class="grow"></span>
              <span class="faint small">clôture dans {remaining(Date.parse(x.e.ends_at) - app.now)}</span>
            </div>
            <p class="faint small">{x.e.track.name} · {x.e.cars.map((c) => c.name).join(', ')}</p>
            <div class="stand">
              <div>
                <div class="k">En tête</div>
                <div class="val">{x.lead ? lapTime(x.lead.best_ms) : '—'}</div>
                <div class="faint small">{x.lead ? driverName(x.lead.driver_id) : 'Aucun tour'}</div>
              </div>
              <div>
                <div class="k">Écart</div>
                <div class="val">{#if x.second?.best_ms}{gap(x.second.best_ms - x.lead.best_ms)}<span class="unit">s</span>{:else}—{/if}</div>
                <div class="faint small">{x.second ? `${driverName(x.second.driver_id)} en P2` : ''}</div>
              </div>
              <div>
                <div class="k">Moi</div>
                <div class="val">{x.me?.position ? `P${x.me.position}` : '—'}</div>
                <div class="faint small">{x.me?.best_ms ? lapTime(x.me.best_ms) : 'Pas encore roulé'}</div>
              </div>
            </div>
            <div class="chips">{#each conditionsSummary(x.e.conditions).slice(0, 4) as s}<span class="chip">{s}</span>{/each}</div>
          </button>
          <footer class="row">
            {#if x.cs?.missing.length}<span class="badge warn">{x.cs.missing.length} contenu{x.cs.missing.length > 1 ? 's' : ''} manquant{x.cs.missing.length > 1 ? 's' : ''}</span>{/if}
            <span class="grow"></span>
            <QuickPlay ev={x.e} compact />
          </footer>
        </article>
      {/each}
    </div>
  {:else}
    <div class="card"><p class="empty">Aucun événement en cours. Créez-en un : circuit, voiture, conditions et fenêtre de temps.</p></div>
  {/if}
</section>

<div class="two">
  <section class="card">
    <header><h2>Activité récente</h2></header>
    {#if feed.length}
      <ul class="feed">
        {#each feed as it}
          <li>
            <button class="line" onclick={() => openEvent(it.event.id)}>
              <span class="swatch {isMe(it.lap.driver_id) ? 'a' : 'b'}"></span>
              <span class="strong">{driverName(it.lap.driver_id)}</span>
              <span class="muted">{it.first ? 'signe' : 'améliore en'}</span>
              <span class="strong num">{lapTime(it.lap.lap_time_ms)}</span>
              {#if it.gain}<span class="muted num">({gap(-it.gain)})</span>{/if}
              <span class="muted">sur {it.event.name}</span>
              {#if it.leader && !it.first}<span class="badge lead">Prend la tête</span>{/if}
              <span class="grow"></span>
              <span class="faint">{dateTime(it.lap.recorded_at)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="empty">Rien pour l'instant.</p>
    {/if}
  </section>

  <section class="card">
    <header><h2>À venir</h2></header>
    {#if upcoming.length}
      <ul class="feed">
        {#each upcoming as x}
          <li>
            <button class="line" onclick={() => openEvent(x.e.id)}>
              <span class="strong">{x.e.name}</span>
              <span class="grow"></span>
              {#if x.cs?.missing.length}<span class="badge warn">Contenu manquant</span>{/if}
              <span class="faint">ouvre dans {remaining(Date.parse(x.e.starts_at) - app.now)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="empty">Aucun événement programmé.</p>
    {/if}
  </section>
</div>

<style>
  .sh { margin-bottom: 12px; }
  .sh h2 { font-size: 17px; }
  .small { font-size: 12px; }
  .strong { font-weight: 500; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(380px, 1fr)); gap: 12px; }
  .ev { padding: 0; display: flex; flex-direction: column; }
  .open { all: unset; display: flex; flex-direction: column; gap: 6px; padding: 14px 16px 10px; cursor: pointer; border-radius: var(--radius-lg) var(--radius-lg) 0 0; }
  .open:hover { background: var(--panel-2); }
  .name { font-size: 15px; font-weight: 600; color: var(--text); }
  .stand { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; margin-top: 6px; padding: 10px 0; border-top: 1px solid var(--line-2); border-bottom: 1px solid var(--line-2); }
  .stand .k { font-size: 11px; color: var(--text-3); }
  .stand .val { font-size: 17px; font-weight: 500; }
  .chips { display: flex; gap: 5px; flex-wrap: wrap; margin-top: 4px; }
  .chips .chip { font-size: 11px; }
  .ev footer { padding: 8px 16px 12px; gap: 8px; }
  .two { display: grid; grid-template-columns: 3fr 2fr; gap: 16px; align-items: start; }
  .feed { list-style: none; margin: 0; padding: 0; }
  .feed li { border-bottom: 1px solid var(--line-2); }
  .feed li:last-child { border-bottom: none; }
  .line { all: unset; display: flex; align-items: center; gap: 7px; width: 100%; padding: 8px 4px; font-size: 13px; cursor: pointer; box-sizing: border-box; }
  .line:hover { background: var(--panel-2); }
</style>
