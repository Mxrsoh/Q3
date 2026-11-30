<script>
  import { app, backend, setTheme, syncQueue, driverName, loadContent } from '../lib/state.svelte.js';
  import { isTauri, call, checkUpdate, installUpdate } from '../lib/tauri.js';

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

{#if saved}<div class="alert ok">{saved}</div>{/if}

<div class="cols">
  <section class="card">
    <header><h2>Compte</h2>{#if backend.mode === 'demo'}<span class="badge">Démonstration</span>{/if}</header>
    <div class="field">
      <label for="ps">Pseudo affiché</label>
      <div class="row"><input id="ps" class="grow" bind:value={pseudo} maxlength="24" /><button onclick={savePseudo} disabled={pseudo.trim().length < 2}>Enregistrer</button></div>
    </div>
    {#if backend.mode === 'supabase'}
      <p class="faint small mt">Connecté : {app.user?.email}</p>
      <button class="mt" onclick={() => backend.signOut()}>Se déconnecter</button>
    {:else}
      <p class="faint small mt">Aucun projet Supabase configuré dans cette version : les données sont simulées et rien n'est envoyé.</p>
    {/if}
  </section>

  <section class="card">
    <header><h2>Apparence</h2></header>
    <div class="row">
      <div class="seg">
        <button class:active={app.theme === 'light'} onclick={() => setTheme('light')}>Clair</button>
        <button class:active={app.theme === 'dark'} onclick={() => setTheme('dark')}>Sombre</button>
      </div>
    </div>
  </section>

  {#if isTauri && settings}
    <section class="card">
      <header><h2>Assetto Corsa</h2>{#if paths?.exists}<span class="badge ok">Dossier trouvé</span>{:else}<span class="badge warn">Dossier introuvable</span>{/if}</header>
      <div class="field">
        <label for="inst">Dossier du jeu (celui de acs.exe)</label>
        <input id="inst" placeholder={paths?.install ?? 'Non détecté : indiquez le dossier assettocorsa'} bind:value={settings.ac_install_override} />
        <span class="faint small">Détecté via Steam : {paths?.install ?? 'non trouvé'} · {app.content ? `${app.content.cars.length} voitures, ${app.content.tracks.length} circuits` : app.contentError ?? 'contenu non chargé'}</span>
      </div>
      <div class="field mt">
        <label for="doc">Dossier « Documents\Assetto Corsa »</label>
        <input id="doc" placeholder={paths?.default_documents} bind:value={settings.ac_documents_override} />
        <span class="faint small">Laisser vide pour l'emplacement standard. Setups : {paths?.setups}</span>
      </div>
      <div class="row mt">
        <button class="primary" onclick={async () => { await saveSettings(); await loadContent(true); }}>Enregistrer</button>
        <button class="ghost" onclick={() => loadContent(true)}>Relire le contenu du jeu</button>
      </div>
    </section>

    <section class="card">
      <header><h2>Enregistreur</h2></header>
      <div class="row">
        <button class:active={!settings.simulation} onclick={() => ((settings.simulation = false), saveSettings())}>Assetto Corsa</button>
        <button class:active={settings.simulation} onclick={() => ((settings.simulation = true), saveSettings())}>Simulateur</button>
      </div>
      <p class="faint small mt">Le simulateur roule des tours sur un circuit de test, pour essayer l'appli sans le jeu. Ses tours sont marqués « simulé » et ne comptent jamais au classement.</p>
      <div class="grid2 mt">
        <div class="field">
          <label for="sp">Accélération du simulateur</label>
          <select id="sp" bind:value={settings.sim_speed} onchange={saveSettings}>
            {#each [1, 4, 8, 16] as s}<option value={s}>× {s}</option>{/each}
          </select>
        </div>
        <div class="field">
          <label for="to">Roues hors piste tolérées</label>
          <select id="to" bind:value={settings.allowed_tyres_out} onchange={saveSettings}>
            {#each [1, 2, 3] as s}<option value={s}>{s}</option>{/each}
          </select>
          <span class="faint small">Au-delà, le tour est marqué « Coupe de piste ». Règle AC : 2.</span>
        </div>
      </div>
    </section>

    <section class="card">
      <header><h2>Envoi des tours</h2></header>
      <p><span class="num strong">{app.queue}</span> <span class="muted">tour{app.queue > 1 ? 's' : ''} en attente sur ce PC</span></p>
      {#if app.lastSyncError}<p class="faint small mt">Dernière erreur : {app.lastSyncError}</p>{/if}
      <button class="mt" onclick={syncQueue} disabled={app.syncing || backend.mode !== 'supabase'}>{app.syncing ? 'Envoi…' : 'Envoyer maintenant'}</button>
    </section>

    <section class="card">
      <header><h2>Application</h2><span class="faint small">Version {version}</span></header>
      <div class="row">
        <button onclick={check}>Rechercher une mise à jour</button>
        {#if update}<button class="primary" onclick={install}>Installer et redémarrer</button>{/if}
      </div>
      {#if updState}<p class="faint small mt">{updState}</p>{/if}
    </section>
  {/if}
</div>

<style>
  .cols { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; align-items: start; }
  .grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  .mt { margin-top: 12px; }
  .small { font-size: 12px; }
  .strong { font-weight: 600; font-size: 16px; }
  .alert.ok { border-left-color: var(--ok); }
</style>
