<script>
  // Chronos d'un événement, par session de roulage : les 5 meilleurs tours retenus de
  // chaque session, du plus rapide au plus lent.
  import { app, driverName, isMe } from '../lib/state.svelte.js';
  import { sessions } from '../lib/ranking.js';
  import { lapTime, gap, sector, dateTime } from '../lib/format.js';

  let { laps, multiCar = false, cars = [] } = $props();

  const KEEP = 5;
  let driver = $state('');
  let picked = $state([]);

  const all = $derived(sessions(laps).filter((s) => !driver || s.driver_id === driver));
  // Tours lancés non retenus : affichés en grisé avec la raison du rejet.
  const rejected = (s) => s.laps.filter((l) => l.kind === 'flying' && l.source !== 'simulation' && !s.counted.includes(l));
  const reason = (l) => l.invalid_reason || (l.conform_reasons?.length ? l.conform_reasons.join(' ; ') : 'Non retenu');
  const shown = $derived(all.filter((s) => s.counted.length || rejected(s).length));
  // Référence des écarts : meilleur tour de l'événement.
  const best = $derived(Math.min(...all.flatMap((s) => s.counted.map((l) => l.lap_time_ms))));
  const nSect = $derived(Math.max(0, ...shown.flatMap((s) => s.counted.slice(0, KEEP).map((l) => l.sectors_ms?.length || 0))));
  const carName = (id) => cars.find((c) => c.id === id)?.name ?? id;
  const time = (iso) => new Date(iso).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });

  function toggle(id) {
    picked = picked.includes(id) ? picked.filter((x) => x !== id) : [...picked, id].slice(-2);
  }
  function compare() {
    app.compare = { a: picked[0] ?? null, b: picked[1] ?? null };
    app.page = 'telemetrie';
  }
</script>

<header class="bar">
  <select bind:value={driver} aria-label="Pilote">
    <option value="">Tous les pilotes</option>
    {#each app.profiles as p}<option value={p.id}>{p.pseudo}</option>{/each}
  </select>
  <div class="grow"></div>
  <button class="primary" disabled={picked.length === 0} onclick={compare} title="Cochez un ou deux tours">
    Comparer <span class="num">{picked.length}/2</span>
  </button>
</header>

{#if shown.length}
  <table>
    <thead>
      <tr>
        <th></th>
        <th class="r">#</th>
        {#if multiCar}<th>Voiture</th>{/if}
        <th class="r">Tour</th>
        <th class="r">Temps</th>
        <th class="r">Écart</th>
        {#each Array(nSect) as _, i}<th class="r">S{i + 1}</th>{/each}
        <th>Setup</th>
        <th class="r">Heure</th>
      </tr>
    </thead>
    {#each shown as s (s.id)}
      <tbody>
        <tr class="sess">
          <td colspan={7 + nSect + (multiCar ? 1 : 0)}>
            <div class="row">
              <span class="swatch {isMe(s.driver_id) ? 'a' : 'b'}"></span><span class="who">{driverName(s.driver_id)}</span>
              <span class="num faint small">{dateTime(s.start)}</span>
              <span class="grow"></span>
              <span class="num faint small">{s.counted.length}/{s.laps.length}</span>
            </div>
          </td>
        </tr>
        {#each s.counted.slice(0, KEEP) as l, i (l.id)}
          <tr class:sel={picked.includes(l.id)}>
            <td class="ck">
              <input type="checkbox" disabled={!l.has_telemetry} checked={picked.includes(l.id)} onchange={() => toggle(l.id)}
                title={l.has_telemetry ? 'Sélectionner pour comparer' : 'Pas de télémétrie pour ce tour'} />
            </td>
            <td class="r faint">{i + 1}</td>
            {#if multiCar}<td class="muted">{carName(l.car)}</td>{/if}
            <td class="r faint">T{l.lap_number}</td>
            <td class="r strong" class:best={l.lap_time_ms === best}>{lapTime(l.lap_time_ms)}</td>
            <td class="r muted">{l.lap_time_ms !== best ? gap(l.lap_time_ms - best) : '—'}</td>
            {#each Array(nSect) as _, k}<td class="r muted">{sector(l.sectors_ms?.[k])}</td>{/each}
            <td class="muted" title={l.setup_inferred ? 'Setup déduit : dernier fichier enregistré pour cette voiture et ce circuit' : ''}>
              {l.setup_name || '—'}{#if l.setup_name && l.setup_inferred}<span class="faint"> *</span>{/if}
            </td>
            <td class="r faint">{time(l.recorded_at)}</td>
          </tr>
        {/each}
        {#each rejected(s) as l (l.id)}
          <tr class="rej">
            <td></td>
            <td class="r faint">—</td>
            {#if multiCar}<td class="muted">{carName(l.car)}</td>{/if}
            <td class="r faint">T{l.lap_number}</td>
            <td class="r">{lapTime(l.lap_time_ms)}</td>
            <td class="muted why" colspan={2 + nSect}>{reason(l)}</td>
            <td class="r faint">{time(l.recorded_at)}</td>
          </tr>
        {/each}
      </tbody>
    {/each}
  </table>
{:else}
  <p class="empty">Aucun tour retenu pour l'instant.</p>
{/if}

<style>
  .bar { padding: 10px 18px; border-bottom: 1px solid var(--line); }
  .ck { width: 1%; }
  tr.sess td { padding-top: 14px; padding-bottom: 8px; background: var(--panel-2); border-bottom: 1px solid var(--line); border-top: 1px solid var(--line); }
  tr.sess .who { font-size: 14px; }
  tbody:first-of-type tr.sess td { border-top: none; }
  tr.rej td { opacity: 0.55; }
  tr.rej .why { white-space: normal; }
</style>
