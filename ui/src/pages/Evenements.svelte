<script>
  import { app, driverName, isMe, openEvent } from '../lib/state.svelte.js';
  import { standings } from '../lib/ranking.js';
  import { lapsOfEvent, eventStatus, STATUS_LABEL, contentStatus } from '../lib/events.js';
  import { lapTime, gap, dateTime, remaining } from '../lib/format.js';
  import EventForm from '../components/EventForm.svelte';
  import EventDetail from '../components/EventDetail.svelte';
  import QuickPlay from '../components/QuickPlay.svelte';
  import PageHead from '../components/PageHead.svelte';

  let filter = $state('en_cours');
  let q = $state('');

  const ev = $derived(app.events.find((e) => e.id === app.eventId) ?? null);
  const rows = $derived(
    app.events
      .map((e) => {
        const st = standings(lapsOfEvent(app.laps, e));
        return { e, status: eventStatus(e, app.now), lead: st.find((r) => r.position === 1), second: st.find((r) => r.position === 2), me: st.find((r) => isMe(r.driver_id)), cs: contentStatus(e, app.content) };
      })
      .filter((r) => filter === 'tous' || r.status === filter)
      .filter((r) => !q || `${r.e.name} ${r.e.track.name} ${r.e.cars.map((c) => c.name).join(' ')}`.toLowerCase().includes(q.toLowerCase()))
      .sort((a, b) => {
        // En cours : clôture la plus proche d'abord ; à venir : ouverture la plus proche ; terminés : plus récents.
        if (a.status !== b.status) return ['en_cours', 'a_venir', 'terminee'].indexOf(a.status) - ['en_cours', 'a_venir', 'terminee'].indexOf(b.status);
        if (a.status === 'terminee') return a.e.ends_at < b.e.ends_at ? 1 : -1;
        if (a.status === 'a_venir') return a.e.starts_at < b.e.starts_at ? -1 : 1;
        return a.e.ends_at < b.e.ends_at ? -1 : 1;
      }),
  );
  const count = (s) => app.events.filter((e) => eventStatus(e, app.now) === s).length;
</script>

{#if app.editing}
  <EventForm ev={app.editing.ev ?? null} championshipId={app.editing.championshipId ?? null} />
{:else if ev}
  <EventDetail {ev} />
{:else}
  <PageHead title="Événements">
    <input class="search" placeholder="Rechercher" bind:value={q} />
  </PageHead>

  <div class="tabs">
    {#each [['en_cours', 'En cours', count('en_cours')], ['a_venir', 'À venir', count('a_venir')], ['terminee', 'Terminés', count('terminee')], ['tous', 'Tous', app.events.length]] as [id, label, n]}
      <button class="tab" class:on={filter === id} onclick={() => (filter = id)}>{label} <span class="n">{n}</span></button>
    {/each}
  </div>

  <section class="card">
    {#if rows.length}
      <table>
        <thead>
          <tr>
            <th>Événement</th>
            <th>État</th>
            <th>En tête</th>
            <th class="r">Meilleur</th>
            <th class="r">Écart</th>
            <th class="r">Moi</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each rows as r (r.e.id)}
            <tr class="click" onclick={() => openEvent(r.e.id)}>
              <td>
                <div class="row nm" title={r.e.track.name}>
                  <span class="ename">{r.e.name}</span>
                  {#if r.cs?.missing.length}<span class="badge warn" title="Contenu manquant sur ce PC">{r.cs.missing.length} manquant{r.cs.missing.length > 1 ? 's' : ''}</span>{/if}
                </div>
              </td>
              <td>
                <div class="row">
                  <span class="badge {r.status === 'en_cours' ? 'live' : ''}">{STATUS_LABEL[r.status]}</span>
                  <span class="num faint small">
                    {#if r.status === 'en_cours'}{remaining(Date.parse(r.e.ends_at) - app.now)}{:else if r.status === 'a_venir'}{dateTime(r.e.starts_at)}{:else}{dateTime(r.e.ends_at)}{/if}
                  </span>
                </div>
              </td>
              <td>{#if r.lead}<span class="swatch {isMe(r.lead.driver_id) ? 'a' : 'b'}"></span><span class="who sm">{driverName(r.lead.driver_id)}</span>{:else}<span class="faint">—</span>{/if}</td>
              <td class="r">{r.lead ? lapTime(r.lead.best_ms) : ''}</td>
              <td class="r muted">{r.second?.best_ms ? gap(r.second.best_ms - r.lead.best_ms) : ''}</td>
              <td class="r" class:accent={r.me?.position === 1}>{r.me?.position ? `P${r.me.position}` : '—'}</td>
              <td class="acts-c">
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div class="acts" onclick={(e) => e.stopPropagation()}>
                  {#if r.status !== 'terminee'}<QuickPlay ev={r.e} compact />{/if}
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="empty">Aucun événement.</p>
    {/if}
  </section>
{/if}

<style>
  .search { width: 240px; }
  .tabs { margin-bottom: -8px; }
  td { vertical-align: middle; }
  .nm { flex-wrap: wrap; white-space: normal; row-gap: 4px; }
  .who.sm { font-size: 14px; }
  .acts-c { width: 1%; }
  .acts { display: flex; justify-content: flex-end; }
</style>
