<script>
  import { app, backend, driverName, isMe, openEvent } from '../lib/state.svelte.js';
  import { championshipTable, standings } from '../lib/ranking.js';
  import { eventStatus, lapsOfEvent, STATUS_LABEL } from '../lib/events.js';
  import { dayMonth, lapTime, gap, initials } from '../lib/format.js';
  import PageHead from '../components/PageHead.svelte';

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

<PageHead title="Championnat">
  {#if app.championships.length}
    <select bind:value={champId} aria-label="Championnat">
      {#each app.championships as c}<option value={c.id}>{c.name}</option>{/each}
    </select>
    {#if champ}<span class="badge" title="Barème">{champ.points.join(' – ')} pts</span>{/if}
  {/if}
  <button onclick={() => (creating = !creating)}>Nouveau championnat</button>
  {#if champ}<button class="primary" onclick={newEvent}>+ Événement</button>{/if}
</PageHead>

{#if err}<div class="alert">{err}</div>{/if}

{#if creating}
  <form class="card" onsubmit={createChamp}>
    <header><h2>Nouveau championnat</h2></header>
    <div class="in row create">
      <div class="field grow"><label for="cn">Nom</label><input id="cn" bind:value={cName} required placeholder="Hiver 2026" /></div>
      <div class="field">
        <label for="cp">Barème</label>
        <select id="cp" bind:value={cPreset}>{#each PRESETS as p}<option value={p.id}>{p.label}</option>{/each}</select>
      </div>
      <button class="primary" type="submit">Créer</button>
      <button class="ghost" type="button" onclick={() => (creating = false)}>Annuler</button>
    </div>
  </form>
{/if}

{#if champ}
  <section class="card">
    <header><h2>Classement général</h2></header>
    <table>
      <thead>
        <tr>
          <th>Pos</th>
          <th>Pilote</th>
          <th class="r">Points</th>
          <th class="r">Victoires</th>
          {#each table.events as r}<th class="r" title={r.track.name}>{r.name}</th>{/each}
        </tr>
      </thead>
      <tbody>
        {#each table.rows as row, i}
          <tr class:me={isMe(row.driver_id)}>
            <td><span class="pos" class:p1={i === 0}>{i + 1}</span></td>
            <td>
              <span class="pilot">
                <span class="av" class:a={isMe(row.driver_id)}>{initials(driverName(row.driver_id))}</span>
                <span class="who">{driverName(row.driver_id)}</span>
              </span>
            </td>
            <td class="r pts">{row.points}</td>
            <td class="r">{row.wins}</td>
            {#each table.events as r}
              {@const st = eventStatus(r, app.now)}
              <td class="r">
                {#if row.per[r.id]}{row.per[r.id].points}<span class="unit">P{row.per[r.id].position}</span>
                {:else if st === 'terminee'}<span class="faint">0</span>
                {:else}<span class="faint">{st === 'en_cours' ? '…' : '—'}</span>{/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </section>

  <section class="card">
    <header><h2>Événements</h2></header>
    {#if table.events.length}
      <table>
        <thead>
          <tr><th>Événement</th><th>Circuit</th><th>Fenêtre</th><th>État</th><th>En tête</th><th class="r">Meilleur</th><th class="r">Écart</th></tr>
        </thead>
        <tbody>
          {#each table.events as r (r.id)}
            {@const st = eventStatus(r, app.now)}
            {@const lead = leaderOf(r)}
            <tr class="click" onclick={() => openEvent(r.id)}>
              <td><span class="ename">{r.name}</span></td>
              <td class="muted">{r.track.name}</td>
              <td class="num faint small">{dayMonth(r.starts_at)} → {dayMonth(r.ends_at)}</td>
              <td><span class="badge {st === 'en_cours' ? 'live' : ''}">{STATUS_LABEL[st]}</span></td>
              <td>{#if lead}<span class="who sm">{lead.name}</span>{:else}<span class="faint">—</span>{/if}</td>
              <td class="r">{lead ? lapTime(lead.time) : ''}</td>
              <td class="r muted">{lead?.gap != null ? gap(lead.gap) : ''}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="empty">Aucun événement dans ce championnat.</p>
    {/if}
  </section>
{:else if !creating}
  <section class="card"><p class="empty">Aucun championnat.</p></section>
{/if}

<style>
  .pts { font-weight: 700; font-size: 15px; color: var(--accent-text); }
  .create { align-items: flex-end; gap: 12px; }
  .who.sm { font-size: 14px; }
</style>
