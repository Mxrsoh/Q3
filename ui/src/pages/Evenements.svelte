<script>
  import { app, driverName, isMe, openEvent } from '../lib/state.svelte.js';
  import { standings } from '../lib/ranking.js';
  import { lapsOfEvent, eventStatus, STATUS_LABEL, contentStatus } from '../lib/events.js';
  import { lapTime, gap, dateTime, remaining } from '../lib/format.js';
  import EventForm from '../components/EventForm.svelte';
  import EventDetail from '../components/EventDetail.svelte';
  import QuickPlay from '../components/QuickPlay.svelte';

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
  <div class="row bar">
    <div class="seg">
      {#each [['en_cours', `En cours (${count('en_cours')})`], ['a_venir', `À venir (${count('a_venir')})`], ['terminee', `Terminés (${count('terminee')})`], ['tous', 'Tous']] as [id, label]}
        <button class:active={filter === id} onclick={() => (filter = id)}>{label}</button>
      {/each}
    </div>
    <input class="search" placeholder="Rechercher" bind:value={q} />
    <div class="grow"></div>
    <button class="cta" onclick={() => (app.editing = {})}><span class="plus">+</span>Nouvel événement</button>
  </div>

  <section class="card">
    {#if rows.length}
      <table>
        <thead>
          <tr>
            <th>Événement</th>
            <th>Fenêtre</th>
            <th>En tête</th>
            <th class="r">Écart</th>
            <th class="r">Moi</th>
            <th>Contenu</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each rows as r (r.e.id)}
            <tr class="click" onclick={() => openEvent(r.e.id)}>
              <td>
                <div class="strong">{r.e.name}</div>
                <div class="faint small">{r.e.track.name} · {r.e.cars.map((c) => c.name).join(', ')}</div>
              </td>
              <td>
                <span class="badge {r.status === 'en_cours' ? 'live' : ''}">{STATUS_LABEL[r.status]}</span>
                <div class="faint small mt2">
                  {#if r.status === 'en_cours'}clôture dans {remaining(Date.parse(r.e.ends_at) - app.now)}{:else if r.status === 'a_venir'}ouvre le {dateTime(r.e.starts_at)}{:else}clos le {dateTime(r.e.ends_at)}{/if}
                </div>
              </td>
              <td>{#if r.lead}<span class="swatch {isMe(r.lead.driver_id) ? 'a' : 'b'}"></span>{driverName(r.lead.driver_id)} <span class="muted">{lapTime(r.lead.best_ms)}</span>{:else}<span class="faint">—</span>{/if}</td>
              <td class="r muted">{r.second?.best_ms ? gap(r.second.best_ms - r.lead.best_ms) : ''}</td>
              <td class="r">{r.me?.position ? `P${r.me.position}` : '—'}</td>
              <td>
                {#if !r.cs}<span class="faint small">—</span>
                {:else if r.cs.missing.length}<span class="badge warn">{r.cs.missing.length} manquant{r.cs.missing.length > 1 ? 's' : ''}</span>
                {:else}<span class="badge ok">Installé</span>{/if}
              </td>
              <td class="r">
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
      <p class="empty">Aucun événement dans cette catégorie.</p>
    {/if}
  </section>
{/if}

<style>
  .bar { flex-wrap: wrap; }
  .search { width: 240px; }
  .strong { font-weight: 500; }
  .small { font-size: 12px; }
  .mt2 { margin-top: 3px; }
  .click { cursor: pointer; }
  .click:hover td { background: var(--panel-2); }
  td { vertical-align: middle; }
  .acts { display: flex; justify-content: flex-end; }
</style>
