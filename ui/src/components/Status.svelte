<script>
  // Barre d'état en bas de fenêtre : enregistreur, envoi des tours, version.
  import { app, backend } from '../lib/state.svelte.js';
  import { isTauri } from '../lib/tauri.js';
  import { lapTime, prettyId } from '../lib/format.js';

  const r = $derived(app.recorder);
  const rec = $derived.by(() => {
    if (!isTauri) return { cls: '', text: 'Enregistreur indisponible (navigateur)' };
    if (!r || !r.connected) return { cls: '', text: r?.source === 'simulation' ? 'Simulateur arrêté' : 'Assetto Corsa non détecté' };
    const who = r.source === 'simulation' ? 'Simulateur' : 'Assetto Corsa';
    if (!r.live) return { cls: 'warn', text: `${who} · en pause` };
    if (r.in_pit_lane) return { cls: 'ok', text: `${who} · voie des stands` };
    return { cls: 'live', text: `${who} · en piste · ${lapTime(r.lap_ms)}` };
  });
  const sync = $derived.by(() => {
    if (!isTauri || backend.mode !== 'supabase') return null;
    if (app.lastSyncError) return { cls: 'err', text: `Envoi en échec · ${app.queue} en attente`, title: app.lastSyncError };
    if (app.queue > 0) return { cls: 'warn', text: `${app.queue} tour${app.queue > 1 ? 's' : ''} à envoyer` };
    return { cls: 'ok', text: 'Synchronisé' };
  });
</script>

<footer class="status">
  <span class="it {rec.cls}"><i></i>{rec.text}</span>
  {#if r?.connected && r.car}<span class="it plain">{prettyId(r.car)} · {prettyId(r.track)}</span>{/if}
  {#if sync}<span class="it {sync.cls}" title={sync.title}><i></i>{sync.text}</span>{/if}
  {#if backend.mode === 'demo'}<span class="it warn"><i></i>Démonstration</span>{/if}
  <span class="grow"></span>
  <span class="it plain">Q3 v{__APP_VERSION__}</span>
</footer>

<style>
  .status {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 22px;
    height: 28px;
    padding: 0 16px;
    border-top: 1px solid var(--line);
    background: var(--panel);
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
  }
  .it { display: inline-flex; align-items: center; gap: 7px; }
  .it i { width: 6px; height: 6px; border-radius: 50%; background: var(--text-3); }
  .ok i { background: var(--ok); }
  .live { color: var(--accent-text); }
  .live i { background: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
  .warn i { background: var(--warn); }
  .err { color: var(--danger); }
  .err i { background: var(--danger); }
</style>
