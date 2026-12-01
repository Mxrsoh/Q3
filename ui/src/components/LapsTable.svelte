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

<div class="row bar">
  <select bind:value={driver}>
    <option value="">Tous les pilotes</option>
    {#each app.profiles as p}<option value={p.id}>{p.pseudo}</option>{/each}
  </select>
  <span class="faint small">{KEEP} meilleurs tours retenus par session</span>
  <div class="grow"></div>
  <span class="faint small">{picked.length}/2 sélectionnés</span>
  <button class="primary" disabled={picked.length === 0} onclick={compare}>Comparer la télémétrie</button>
</div>

{#if shown.length}
  <table>
    <thead>
      <tr>
        <th></th>
        <th class="r">Rang</th>
        {#if multiCar}<th>Voiture</th>{/if}
        <th class="r">Tour</th>
        <th class="r">Temps</th>
        <th class="r">Écart</th>
        {#each Array(nSect) as _, i}<th class="r">S{i + 1}</th>{/each}
        <th>Setup</th>
        <th>Heure</th>
      </tr>
    </thead>
    {#each shown as s (s.id)}
      {@const hidden = s.laps.length - Math.min(KEEP, s.counted.length)}
      <tbody>
        <tr class="sess">
          <td colspan={7 + nSect + (multiCar ? 1 : 0)}>
            <span class="swatch {isMe(s.driver_id) ? 'a' : 'b'}"></span><span class="strong">{driverName(s.driver_id)}</span>
            <span class="muted">· session du {dateTime(s.start)}</span>
            <span class="faint">· {s.laps.length} tour{s.laps.length > 1 ? 's' : ''}, {s.counted.length} retenu{s.counted.length > 1 ? 's' : ''}{hidden > 0 ? `, ${hidden} masqué${hidden > 1 ? 's' : ''}` : ''}</span>
          </td>
        </tr>
        {#each s.counted.slice(0, KEEP) as l, i (l.id)}
          <tr class:sel={picked.includes(l.id)}>
            <td>
              <input type="checkbox" disabled={!l.has_telemetry} checked={picked.includes(l.id)} onchange={() => toggle(l.id)}
                title={l.has_telemetry ? 'Sélectionner pour comparer' : 'Pas de télémétrie pour ce tour'} />
            </td>
            <td class="r faint">{i + 1}</td>
            {#if multiCar}<td class="muted">{carName(l.car)}</td>{/if}
            <td class="r muted">{l.lap_number}</td>
            <td class="r strong" class:best={l.lap_time_ms === best}>{lapTime(l.lap_time_ms)}</td>
            <td class="r muted">{l.lap_time_ms !== best ? gap(l.lap_time_ms - best) : ''}</td>
            {#each Array(nSect) as _, k}<td class="r muted">{sector(l.sectors_ms?.[k])}</td>{/each}
            <td class="muted" title={l.setup_inferred ? 'Déduit : dernier setup enregistré pour cette voiture et ce circuit' : ''}>
              {l.setup_name || '—'}{#if l.setup_name && l.setup_inferred}<span class="faint"> *</span>{/if}
            </td>
            <td class="muted">{time(l.recorded_at)}</td>
          </tr>
        {/each}
        {#each rejected(s) as l (l.id)}
          <tr class="rej">
            <td></td>
            <td class="r faint">—</td>
            {#if multiCar}<td class="muted">{carName(l.car)}</td>{/if}
            <td class="r muted">{l.lap_number}</td>
            <td class="r">{lapTime(l.lap_time_ms)}</td>
            <td class="muted" colspan={2 + nSect}>{reason(l)}</td>
            <td></td>
            <td class="muted">{time(l.recorded_at)}</td>
          </tr>
        {/each}
      </tbody>
    {/each}
  </table>
  <p class="faint small foot">
    Les tours grisés ne sont pas retenus, la raison est indiquée. Sont retenus les tours lancés, sans coupe et conformes aux conditions de l'événement. Écart : par rapport au meilleur tour de l'événement.
    * setup déduit (dernier fichier enregistré).
  </p>
{:else}
  <p class="empty">Aucun tour retenu pour l'instant.</p>
{/if}

<style>
  .bar { flex-wrap: wrap; margin-bottom: 12px; }
  .small { font-size: 12px; }
  .strong { font-weight: 500; }
  td.best { color: var(--accent); }
  tr.sess td { padding-top: 16px; font-size: 13px; border-bottom: 1px solid var(--line); background: transparent; }
  tbody:first-of-type tr.sess td { padding-top: 8px; }
  tr.rej td { opacity: 0.55; font-size: 12.5px; }
  .foot { margin-top: 10px; white-space: normal; }
</style>
