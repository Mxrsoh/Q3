<script>
  import { app, backend } from '../lib/state.svelte.js';
  import { isTauri } from '../lib/tauri.js';
  import { lapTime, prettyId } from '../lib/format.js';

  const r = $derived(app.recorder);
  const label = $derived.by(() => {
    if (!isTauri) return { cls: '', text: 'Enregistreur indisponible (navigateur)' };
    if (!r || !r.connected) return { cls: '', text: r?.source === 'simulation' ? 'Simulateur arrêté' : 'Assetto Corsa non détecté' };
    const who = r.source === 'simulation' ? 'Simulateur' : 'AC';
    if (!r.live) return { cls: 'warn', text: `${who} : en pause` };
    if (r.in_pit_lane) return { cls: 'ok', text: `${who} : voie des stands` };
    return { cls: 'live', text: `${who} : en piste · ${lapTime(r.lap_ms)}` };
  });
</script>

<div class="status">
  {#if r?.connected && r.car}
    <span class="faint combo">{prettyId(r.car)} · {prettyId(r.track)}</span>
  {/if}
  <span class="badge {label.cls}">{label.text}</span>
  {#if isTauri}
    {#if app.lastSyncError && backend.mode === 'supabase'}
      <span class="badge warn" title={app.lastSyncError}>Envoi en échec · {app.queue} en attente</span>
    {:else if app.queue > 0 && backend.mode === 'supabase'}
      <span class="badge warn">{app.queue} tour{app.queue > 1 ? 's' : ''} à envoyer</span>
    {:else if backend.mode === 'supabase'}
      <span class="badge ok">Synchronisé</span>
    {/if}
  {/if}
</div>

<style>
  .status { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .combo { font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
