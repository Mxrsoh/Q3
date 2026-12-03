<script>
  // Chronos d'un événement, par session de roulage : tous les tours, dans l'ordre roulé ou
  // du plus rapide au plus lent. Les tours qui ne comptent pas au classement sont grisés,
  // avec la raison (sortie des stands, non conforme…).
  import { app, driverName, isMe } from '../lib/state.svelte.js';
  import { sessions, counts, whyNot } from '../lib/ranking.js';
  import { lapTime, gap, sector, dateTime } from '../lib/format.js';

  let { laps, multiCar = false, cars = [] } = $props();

  let driver = $state('');
  let order = $state('roule');
  let picked = $state([]);

  const all = $derived(sessions(laps).filter((s) => !driver || s.driver_id === driver));
  const ordered = (s) => (order === 'temps' ? [...s.laps].sort((a, b) => a.lap_time_ms - b.lap_time_ms) : s.laps);
  // Référence des écarts : meilleur tour retenu de l'événement.
  const best = $derived(Math.min(...all.flatMap((s) => s.counted.map((l) => l.lap_time_ms))));
  const nSect = $derived(Math.max(0, ...all.flatMap((s) => s.laps.map((l) => l.sectors_ms?.length || 0))));
  // Meilleur secteur de l'événement parmi les tours retenus.
  const bestSect = $derived(Array.from({ length: nSect }, (_, i) => Math.min(...all.flatMap((s) => s.counted.map((l) => l.sectors_ms?.[i] ?? Infinity)))));
  const total = $derived(all.reduce((n, s) => n + s.laps.length, 0));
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
  <div class="seg" role="group" aria-label="Ordre des tours">
    <button class="sm" class:active={order === 'roule'} onclick={() => (order = 'roule')}>Ordre roulé</button>
    <button class="sm" class:active={order === 'temps'} onclick={() => (order = 'temps')}>Par temps</button>
  </div>
  <span class="num faint small">{total} tour{total > 1 ? 's' : ''}</span>
  <div class="grow"></div>
  <button class="primary" disabled={picked.length === 0} onclick={compare} title="Cochez un ou deux tours">
    Comparer <span class="num">{picked.length}/2</span>
  </button>
</header>

{#if all.length}
  <table>
    <thead>
      <tr>
        <th></th>
        <th class="r">Tour</th>
        {#if multiCar}<th>Voiture</th>{/if}
        <th class="r">Temps</th>
        <th class="r">Écart</th>
        {#each Array(nSect) as _, i}<th class="r">S{i + 1}</th>{/each}
        <th>Setup</th>
        <th class="r">Heure</th>
        <th>Note</th>
      </tr>
    </thead>
    {#each all as s (s.id)}
      {@const sBest = s.counted[0]?.lap_time_ms}
      <tbody>
        <tr class="sess">
          <td colspan={7 + nSect + (multiCar ? 1 : 0)}>
            <div class="row">
              <span class="swatch {isMe(s.driver_id) ? 'a' : 'b'}"></span><span class="who">{driverName(s.driver_id)}</span>
              <span class="num faint small">{dateTime(s.start)}</span>
              <span class="grow"></span>
              {#if sBest}<span class="num small">Meilleur {lapTime(sBest)}</span>{/if}
              <span class="num faint small" title="Tours retenus / tours roulés">{s.counted.length}/{s.laps.length}</span>
            </div>
          </td>
        </tr>
        {#each ordered(s) as l (l.id)}
          {@const ok = counts(l)}
          {@const why = whyNot(l)}
          <tr class:sel={picked.includes(l.id)} class:rej={!ok}>
            <td class="ck">
              <input type="checkbox" disabled={!l.has_telemetry} checked={picked.includes(l.id)} onchange={() => toggle(l.id)}
                title={l.has_telemetry ? 'Sélectionner pour comparer' : 'Pas de télémétrie pour ce tour'} />
            </td>
            <td class="r faint">T{l.lap_number}</td>
            {#if multiCar}<td class="muted">{carName(l.car)}</td>{/if}
            <td class="r" class:strong={ok} class:best={ok && l.lap_time_ms === best} class:pb={ok && l.lap_time_ms === sBest && l.lap_time_ms !== best}>{lapTime(l.lap_time_ms)}</td>
            <td class="r muted">{ok && isFinite(best) && l.lap_time_ms !== best ? gap(l.lap_time_ms - best) : '—'}</td>
            {#each Array(nSect) as _, k}
              <td class="r muted" class:best={ok && l.sectors_ms?.[k] === bestSect[k]}>{sector(l.sectors_ms?.[k])}</td>
            {/each}
            <td class="muted" title={l.setup_inferred ? 'Setup déduit : dernier fichier enregistré pour cette voiture et ce circuit' : ''}>
              {l.setup_name || '—'}{#if l.setup_name && l.setup_inferred}<span class="faint"> *</span>{/if}
            </td>
            <td class="r faint">{time(l.recorded_at)}</td>
            <td class="muted why">{why ?? ''}</td>
          </tr>
        {/each}
      </tbody>
    {/each}
  </table>
{:else}
  <p class="empty">Aucun tour pour l'instant.</p>
{/if}

<style>
  .bar { padding: 10px 18px; border-bottom: 1px solid var(--line); gap: 12px; }
  .ck { width: 1%; }
  tr.sess td { padding-top: 14px; padding-bottom: 8px; background: var(--panel-2); border-bottom: 1px solid var(--line); border-top: 1px solid var(--line); }
  tr.sess .who { font-size: 14px; }
  tbody:first-of-type tr.sess td { border-top: none; }
  tr.rej td:not(.ck) { opacity: 0.55; }
  .why { white-space: normal; font-size: 12px; }
  td.pb { color: var(--accent); font-weight: 600; }
</style>
