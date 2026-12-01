<script>
  import { app, backend, setTheme, syncQueue, driverName, loadContent } from '../lib/state.svelte.js';
  import { isTauri, call, checkUpdate, installUpdate } from '../lib/tauri.js';
  import PageHead from '../components/PageHead.svelte';

  let settings = $state(null);
  let paths = $state(null);
  let version = $state(null);
  let pseudo = $state('');
  let saved = $state(null);
  let update = $state(null);
  let updState = $state(null);

  $effect(() => {
    pseudo = app.user ? driverName(app.user.id) : '';
  });

  async function load() {
    if (!isTauri) return;
    [settings, paths, version] = await Promise.all([call('settings_get'), call('ac_paths'), call('app_version')]);
  }
  $effect(() => {
    load();
  });

  async function saveSettings() {
    await call('settings_set', { settings: { ...settings, sim_speed: +settings.sim_speed, allowed_tyres_out: +settings.allowed_tyres_out } });
    paths = await call('ac_paths');
    saved = 'Réglages enregistrés.';
    setTimeout(() => (saved = null), 2500);
  }

  async function savePseudo() {
    await backend.updatePseudo(pseudo.trim());
    saved = 'Pseudo mis à jour.';
    setTimeout(() => (saved = null), 2500);
  }

  async function check() {
    updState = 'Recherche…';
    try {
      update = await checkUpdate();
      updState = update ? `Version ${update.version} disponible.` : 'Q3 est à jour.';
    } catch (e) {
      updState = `Recherche impossible : ${e.message || e}`;
    }
  }

  async function install() {
    updState = 'Téléchargement…';
    await installUpdate(update, (p) => (updState = p != null ? `Téléchargement ${Math.round(p * 100)} %` : 'Téléchargement…'));
  }
</script>

<PageHead title="Réglages" />

{#if saved}<div class="alert ok">{saved}</div>{/if}

<div class="cols">
  <section class="card">
    <header><h2>Compte</h2>{#if backend.mode === 'demo'}<span class="badge warn">Démonstration</span>{/if}</header>
    <div class="in stack">
      <div class="field">
        <label for="ps">Pseudo</label>
        <div class="row"><input id="ps" class="grow" bind:value={pseudo} maxlength="24" /><button onclick={savePseudo} disabled={pseudo.trim().length < 2}>Enregistrer</button></div>
      </div>
      <div class="field">
        <span class="lbl">Thème</span>
        <div class="seg">
          <button class:active={app.theme === 'light'} onclick={() => setTheme('light')}>Clair</button>
          <button class:active={app.theme === 'dark'} onclick={() => setTheme('dark')}>Sombre</button>
        </div>
      </div>
      {#if backend.mode === 'supabase'}
        <div class="row">
          <span class="num faint small grow">{app.user?.email}</span>
          <button class="ghost" onclick={() => backend.signOut()}>Se déconnecter</button>
        </div>
      {/if}
    </div>
  </section>

  {#if isTauri && settings}
    <section class="card">
      <header><h2>Assetto Corsa</h2>{#if paths?.exists}<span class="badge ok">Dossier trouvé</span>{:else}<span class="badge warn">Introuvable</span>{/if}</header>
      <div class="in stack">
        <div class="field">
          <label for="inst">Dossier du jeu</label>
          <input id="inst" placeholder={paths?.install ?? 'Dossier assettocorsa (acs.exe)'} bind:value={settings.ac_install_override} />
        </div>
        <div class="field">
          <label for="doc">Documents\Assetto Corsa</label>
          <input id="doc" placeholder={paths?.default_documents} bind:value={settings.ac_documents_override} />
        </div>
        <div class="row">
          <span class="num faint small grow" title={app.contentError ?? ''}>{app.content ? `${app.content.cars.length} voitures · ${app.content.tracks.length} circuits` : 'Contenu non chargé'}</span>
          <button class="ghost" onclick={() => loadContent(true)}>Relire</button>
          <button class="primary" onclick={async () => { await saveSettings(); await loadContent(true); }}>Enregistrer</button>
        </div>
      </div>
    </section>

    <section class="card">
      <header><h2>Enregistreur</h2></header>
      <div class="in stack">
        <div class="field">
          <span class="lbl">Source</span>
          <div class="seg">
            <button class:active={!settings.simulation} onclick={() => ((settings.simulation = false), saveSettings())}>Assetto Corsa</button>
            <button class:active={settings.simulation} onclick={() => ((settings.simulation = true), saveSettings())} title="Tours de test, jamais comptés au classement">Simulateur</button>
          </div>
        </div>
        <div class="grid2">
          <div class="field">
            <label for="sp">Vitesse simulateur</label>
            <select id="sp" bind:value={settings.sim_speed} onchange={saveSettings}>
              {#each [1, 4, 8, 16] as s}<option value={s}>× {s}</option>{/each}
            </select>
          </div>
          <div class="field">
            <label for="to">Roues hors piste</label>
            <select id="to" bind:value={settings.allowed_tyres_out} onchange={saveSettings} title="Au-delà, le tour est marqué « Coupe de piste »">
              {#each [1, 2, 3] as s}<option value={s}>{s}</option>{/each}
            </select>
          </div>
        </div>
      </div>
    </section>

    <section class="card">
      <header><h2>Application</h2><span class="num faint small">v{version}</span></header>
      <div class="in stack">
        <div class="row">
          <span class="lbl grow">Tours en attente</span>
          <span class="num qn">{app.queue}</span>
          <button onclick={syncQueue} disabled={app.syncing || backend.mode !== 'supabase'}>{app.syncing ? 'Envoi…' : 'Envoyer'}</button>
        </div>
        {#if app.lastSyncError}<p class="err small">{app.lastSyncError}</p>{/if}
        <div class="row">
          <span class="lbl grow">Mise à jour</span>
          {#if updState}<span class="num faint small">{updState}</span>{/if}
          {#if update}<button class="primary" onclick={install}>Installer</button>{:else}<button onclick={check}>Rechercher</button>{/if}
        </div>
      </div>
    </section>
  {/if}
</div>

<style>
  .cols { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; align-items: start; }
  .stack { display: flex; flex-direction: column; gap: 18px; }
  .grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  .qn { font-size: 18px; font-weight: 600; margin-right: 8px; }
  .err { color: var(--danger); }
  @media (max-width: 1000px) {
    .cols { grid-template-columns: minmax(0, 1fr); }
  }
</style>
