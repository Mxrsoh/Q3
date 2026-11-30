<script>
  import { app, backend, driverName, isMe, openEvent } from '../lib/state.svelte.js';
  import { championshipTable, standings } from '../lib/ranking.js';
  import { eventStatus, lapsOfEvent, STATUS_LABEL } from '../lib/events.js';
  import { dateTime, lapTime, gap } from '../lib/format.js';

  const PRESETS = [
    { id: 'f1', label: 'F1 : 25 – 18', points: [25, 18] },
    { id: 'win', label: 'Victoire : 1 – 0', points: [1, 0] },
    { id: 'three', label: 'Victoire : 3 – 1', points: [3, 1] },
  ];

  let champId = $state(null);
  let creating = $state(false);
  let cName = $state('');
  let cPreset = $state('f1');
  let err = $state(null);

  $effect(() => {
    if (!champId && app.championships[0]) champId = app.championships[0].id;
  });

  const champ = $derived(app.championships.find((c) => c.id === champId) ?? null);
  const table = $derived(champ ? championshipTable(champ, app.events, app.laps, app.profiles, app.now) : { events: [], rows: [] });

  function leaderOf(ev) {
    const s = standings(lapsOfEvent(app.laps, ev)).filter((x) => x.position != null);
    if (!s.length) return null;
    return { name: driverName(s[0].driver_id), time: s[0].best_ms, gap: s[1]?.best_ms ? s[1].best_ms - s[0].best_ms : null };
  }

  async function createChamp(e) {
    e.preventDefault();
    try {
      const points = PRESETS.find((p) => p.id === cPreset).points;
      const c = await backend.saveChampionship({ name: cName.trim(), points });
      champId = c.id;
      creating = false;
      cName = '';
    } catch (e2) {
      err = e2.message;
    }
  }

  function newEvent() {
    app.editing = { championshipId: champId };
    app.eventId = null;
    app.page = 'evenements';
  }
</script>

<div class="row bar">
  {#if app.championships.length}
    <select bind:value={champId}>
      {#each app.championships as c}<option value={c.id}>{c.name}</option>{/each}
    </select>
    {#if champ}<span class="faint small">Barème : {champ.points.join(' – ')} points</span>{/if}
  {/if}
  <div class="grow"></div>
  <button onclick={() => (creating = !creating)}>Nouveau championnat</button>
  {#if champ}<button class="primary" onclick={newEvent}>Ajouter un événement</button>{/if}
</div>

{#if err}<div class="alert">{err}</div>{/if}

{#if creating}
  <form class="card row create" onsubmit={createChamp}>
    <div class="field grow"><label for="cn">Nom</label><input id="cn" bind:value={cName} required placeholder="Hiver 2026" /></div>
    <div class="field">
      <label for="cp">Barème</label>
      <select id="cp" bind:value={cPreset}>{#each PRESETS as p}<option value={p.id}>{p.label}</option>{/each}</select>
    </div>
    <button class="primary" type="submit">Créer</button>
    <button class="ghost" type="button" onclick={() => (creating = false)}>Annuler</button>
  </form>
{/if}


{#if champ}
  <section class="card">
    <header>
      <h2>Classement général · {champ.name}</h2>
      <span class="faint small">Points attribués à la clôture de chaque événement</span>
    </header>
    <table>
      <thead>
        <tr>
          <th>Pos.</th>
          <th>Pilote</th>
          <th class="r">Points</th>
          <th class="r">Victoires</th>
          {#each table.events as r}<th class="r" title={r.track.name}>{r.name}</th>{/each}
        </tr>
      </thead>
      <tbody>
        {#each table.rows as row, i}
          <tr>
            <td>{i + 1}</td>
            <td><span class="swatch {isMe(row.driver_id) ? 'a' : 'b'}"></span>{driverName(row.driver_id)}</td>
            <td class="r pts">{row.points}</td>
            <td class="r">{row.wins}</td>
            {#each table.events as r}
              {@const st = eventStatus(r, app.now)}
              <td class="r">
                {#if row.per[r.id]}{row.per[r.id].points}<span class="unit">P{row.per[r.id].position}</span>
                {:else if st === 'terminee'}<span class="faint">0</span>
                {:else}<span class="faint">{st === 'en_cours' ? 'en cours' : '—'}</span>{/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{/if}

{#if champ}
  <section class="card">
    <header><h2>Événements du championnat</h2></header>
    {#if table.events.length}
      <table>
        <thead>
          <tr><th>Événement</th><th>Fenêtre</th><th>État</th><th>En tête</th><th class="r">Écart</th></tr>
        </thead>
        <tbody>
          {#each table.events as r (r.id)}
            {@const st = eventStatus(r, app.now)}
            {@const lead = leaderOf(r)}
            <tr class="click" onclick={() => openEvent(r.id)}>
              <td><div class="strong">{r.name}</div><div class="faint small">{r.track.name} · {r.cars.map((c) => c.name).join(', ')}</div></td>
              <td class="muted">{dateTime(r.starts_at)} → {dateTime(r.ends_at)}</td>
              <td><span class="badge {st === 'en_cours' ? 'live' : ''}">{STATUS_LABEL[st]}</span></td>
              <td>{#if lead}{lead.name} <span class="muted">{lapTime(lead.time)}</span>{:else}<span class="faint">—</span>{/if}</td>
              <td class="r muted">{lead?.gap != null ? gap(lead.gap) : ''}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="empty">Aucun événement dans ce championnat. Ajoutez-en un : il compte dès sa clôture.</p>
    {/if}
  </section>
{:else if !creating}
  <section class="card"><p class="empty">Aucun championnat. Un championnat regroupe des événements et additionne leurs points.</p></section>
{/if}

<style>
  .small { font-size: 12px; }
  .strong { font-weight: 500; }
  .pts { font-weight: 600; }
  .create { align-items: flex-end; gap: 12px; }
  .click { cursor: pointer; }
  .click:hover td { background: var(--panel-2); }
</style>
