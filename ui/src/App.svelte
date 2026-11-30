<script>
  import { onMount } from 'svelte';
  import { app, backend, init } from './lib/state.svelte.js';
  import Login from './pages/Login.svelte';
  import Status from './components/Status.svelte';
  import Accueil from './pages/Accueil.svelte';
  import Evenements from './pages/Evenements.svelte';
  import Telemetrie from './pages/Telemetrie.svelte';
  import Setups from './pages/Setups.svelte';
  import Championnat from './pages/Championnat.svelte';
  import Reglages from './pages/Reglages.svelte';

  const pages = [
    { id: 'accueil', label: 'Accueil', c: Accueil },
    { id: 'evenements', label: 'Événements', c: Evenements },
    { id: 'telemetrie', label: 'Télémétrie', c: Telemetrie },
    { id: 'setups', label: 'Setups', c: Setups },
    { id: 'championnat', label: 'Championnat', c: Championnat },
    { id: 'reglages', label: 'Réglages', c: Reglages },
  ];
  const current = $derived(pages.find((p) => p.id === app.page) ?? pages[0]);

  onMount(init);
</script>

{#if !app.ready}
  <div class="splash faint">Chargement…</div>
{:else if !app.user}
  <Login />
{:else}
  <div class="shell">
    <nav>
      <div class="brand">
        <span class="mark">Q3</span>
        <span class="faint">Duels chrono</span>
      </div>
      <button
        class="cta side-cta"
        onclick={() => {
          app.page = 'evenements';
          app.eventId = null;
          app.editing = {};
        }}><span class="plus">+</span>Nouvel événement</button>
      {#each pages as p}
        <button
          class="nav"
          class:on={p.id === app.page}
          onclick={() => {
            if (p.id === 'evenements' && app.page === 'evenements') {
              app.eventId = null;
              app.editing = null;
            }
            app.page = p.id;
          }}>{p.label}</button>
      {/each}
      <div class="grow"></div>
      {#if backend.mode === 'demo'}
        <p class="demo faint">Mode démonstration : données simulées, rien n'est envoyé.</p>
      {/if}
    </nav>
    <main>
      <header class="top">
        <h1>{app.page === 'evenements' && (app.eventId || app.editing) ? 'Événement' : current.label}</h1>
        <Status />
      </header>
      {#if app.toast}
        <div class="toast {app.toast.kind}">{app.toast.text}<button class="ghost" onclick={() => (app.toast = null)}>Fermer</button></div>
      {/if}
      {#if app.error}
        <div class="alert">{app.error}</div>
      {/if}
      <div class="page">
        <current.c />
      </div>
    </main>
  </div>
{/if}

<style>
  .splash { height: 100%; display: grid; place-items: center; }
  .shell { display: grid; grid-template-columns: 216px 1fr; height: 100%; }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 22px 14px;
    border-right: 1px solid var(--line);
    background: var(--panel);
  }
  .brand { display: flex; align-items: baseline; gap: 8px; padding: 0 8px 18px; }
  .mark { font-weight: 600; font-size: 18px; border-bottom: 2px solid var(--accent); line-height: 1.1; }
  .brand .faint { font-size: 12px; }
  .side-cta { margin: 0 0 16px; width: 100%; text-align: center; }
  .nav {
    text-align: left;
    border: 1px solid transparent;
    padding: 7px 10px;
    color: var(--text-2);
    font-weight: 400;
    font-size: 14px;
  }
  .nav:hover { color: var(--text); border-color: transparent; background: var(--panel-2); }
  .nav.on { color: var(--text); background: var(--accent-tint); border-color: transparent; font-weight: 500; box-shadow: inset 2px 0 0 var(--accent); border-radius: 0 var(--radius) var(--radius) 0; }
  .demo { font-size: 12px; padding: 8px; line-height: 1.35; white-space: normal; }
  main { overflow: auto; padding: 26px 36px 48px; min-width: 0; }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 18px; min-height: 32px; }
  .page { display: flex; flex-direction: column; gap: 18px; max-width: 1480px; }
  .alert { margin-bottom: 16px; }
  .toast {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 16px;
    padding: 6px 6px 6px 12px;
    border: 1px solid var(--line);
    border-left: 2px solid var(--ok);
    border-radius: var(--radius);
    background: var(--panel);
    font-size: 13px;
  }
  .toast.warn { border-left-color: var(--warn); }
</style>
