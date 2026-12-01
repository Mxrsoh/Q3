<script>
  import { app, driverName, isMe, openEvent } from '../lib/state.svelte.js';
  import { standings, improvements } from '../lib/ranking.js';
  import { lapsOfEvent, eventStatus, contentStatus } from '../lib/events.js';
  import { lapTime, gap, dateTime, remaining } from '../lib/format.js';
  import QuickPlay from '../components/QuickPlay.svelte';
  import PageHead from '../components/PageHead.svelte';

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

<PageHead title="Accueil" />

<section class="running">
  <h2 class="sec">En cours <span class="n">{live.length}</span></h2>
  {#if live.length}
    <div class="cards">
      {#each live as x (x.e.id)}
        <article class="card ev">
          <button class="open" onclick={() => openEvent(x.e.id)}>
            <div class="row">
              <span class="ename grow">{x.e.name}</span>
              <span class="badge live"><span class="num">{remaining(Date.parse(x.e.ends_at) - app.now)}</span></span>
            </div>
            <p class="sub">{x.e.track.name} · {x.e.cars.map((c) => c.name).join(', ')}</p>
            <div class="stand">
              <div>
                <div class="lbl">En tête</div>
                <div class="val num accent">{x.lead ? lapTime(x.lead.best_ms) : '—'}</div>
              </div>
              <div>
                <div class="lbl">Écart</div>
                <div class="val num">{#if x.second?.best_ms}{gap(x.second.best_ms - x.lead.best_ms)}<span class="unit">s</span>{:else}—{/if}</div>
              </div>
              <div>
                <div class="lbl">Moi</div>
                <div class="val num">{x.me?.position ? `P${x.me.position}` : '—'}</div>
              </div>
            </div>
          </button>
          <footer class="row">
            {#if x.cs?.missing.length}<span class="badge warn">{x.cs.missing.length} manquant{x.cs.missing.length > 1 ? 's' : ''}</span>{/if}
            <span class="grow"></span>
            <QuickPlay ev={x.e} compact />
          </footer>
        </article>
      {/each}
    </div>
  {:else}
    <div class="card"><p class="empty">Aucun événement en cours.</p></div>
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
              <span class="who">{driverName(it.lap.driver_id)}</span>
              <span class="muted ev-n">{it.event.name}</span>
              <span class="grow"></span>
              {#if it.leader && !it.first}<span class="badge lead">En tête</span>{/if}
              {#if it.gain}<span class="num gain">{gap(-it.gain)}</span>{/if}
              <span class="num t">{lapTime(it.lap.lap_time_ms)}</span>
              <span class="num faint d">{dateTime(it.lap.recorded_at)}</span>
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
              <span class="ename sm grow">{x.e.name}</span>
              {#if x.cs?.missing.length}<span class="badge warn">Manquant</span>{/if}
              <span class="num faint d">{remaining(Date.parse(x.e.starts_at) - app.now)}</span>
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
  .running { display: flex; flex-direction: column; gap: 12px; }
  .sec { display: flex; align-items: center; gap: 10px; font-size: 15px; color: var(--text-2); }
  .sec .n { font-family: var(--mono); font-size: 12px; font-weight: 500; color: var(--text-3); }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(320px, 1fr)); gap: 12px; }
  .ev { display: flex; flex-direction: column; border-left: 3px solid var(--accent); }
  .open {
    all: unset;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 16px 18px 14px;
    cursor: pointer;
  }
  .open:hover { background: var(--panel-2); }
  .open:focus-visible { outline: 1px solid var(--accent); }
  .sub { font-size: 13px; color: var(--text-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .stand { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; margin-top: 12px; }
  .stand .val { font-size: 20px; font-weight: 600; margin-top: 2px; }
  .ev footer { padding: 10px 18px; gap: 8px; border-top: 1px solid var(--line-2); }
  .two { display: grid; grid-template-columns: 3fr 2fr; gap: 16px; align-items: start; }
  .feed { list-style: none; margin: 0; padding: 0; }
  .feed li { border-bottom: 1px solid var(--line-2); }
  .feed li:last-child { border-bottom: none; }
  .line {
    all: unset;
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 11px 18px;
    font-size: 13px;
    cursor: pointer;
    box-sizing: border-box;
  }
  .line:hover { background: var(--panel-2); }
  .line .swatch { margin-right: -2px; }
  .ev-n { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .ename.sm { font-size: 15px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .t { font-weight: 600; }
  .d { font-size: 12px; min-width: 92px; text-align: right; }
  @media (max-width: 1100px) {
    .two { grid-template-columns: minmax(0, 1fr); }
  }
</style>
