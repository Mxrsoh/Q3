<script>
  import { onMount } from 'svelte';
  import { app, init, driverName } from './lib/state.svelte.js';
  import { eventStatus } from './lib/events.js';
  import { initials } from './lib/format.js';
  import Login from './pages/Login.svelte';
  import Status from './components/Status.svelte';
  import Icon from './components/Icon.svelte';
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
  const live = $derived(app.events.filter((e) => eventStatus(e, app.now) === 'en_cours').length);
  const me = $derived(app.user ? driverName(app.user.id) : '');

  // Chaque écran s'ouvre en haut de page.
  let mainEl = $state(null);
  $effect(() => {
    app.page;
    app.eventId;
    app.editing;
    if (mainEl) mainEl.scrollTop = 0;
  });

  onMount(init);
</script>

{#if !app.ready}
  <div class="splash"><span class="logo">Q<span class="hl">3</span></span></div>
{:else if !app.user}
  <Login />
{:else}
  <div class="shell">
    <nav>
      <div class="brand">
        <span class="slash"></span>
        <span class="logo">Q<span class="hl">3</span></span>
        <span class="tagline">Duels chrono</span>
      </div>
      <button
        class="cta side-cta"
        onclick={() => {
          app.page = 'evenements';
          app.eventId = null;
          app.editing = {};
        }}><span class="plus">+</span>Nouvel événement</button>
      <div class="links">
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
            }}>
            <Icon name={p.id} />
            <span class="grow">{p.label}</span>
            {#if p.id === 'evenements' && live}<span class="count">{live}</span>{/if}
          </button>
        {/each}
      </div>
      <div class="grow"></div>
      <button class="me" onclick={() => (app.page = 'reglages')} title="Réglages du compte">
        <span class="av a">{initials(me)}</span>
        <span class="who">{me}</span>
      </button>
    </nav>
    <main bind:this={mainEl}>
      {#if app.toast}
        <div class="toast alert {app.toast.kind === 'ok' ? 'ok' : ''}">
          <span class="grow">{app.toast.text}</span>
          <button class="ghost sm" onclick={() => (app.toast = null)}>Fermer</button>
        </div>
      {/if}
      {#if app.error}
        <div class="alert">{app.error}</div>
      {/if}
      <div class="page">
        <current.c />
      </div>
    </main>
    <Status />
  </div>
{/if}

<style>
  .splash { height: 100%; display: grid; place-items: center; }
  .splash .logo { font-size: 64px; opacity: 0.5; }
  .shell { display: grid; grid-template-columns: 240px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) auto; height: 100%; }
  nav {
    display: flex;
    flex-direction: column;
    padding: 24px 0 18px;
    border-right: 1px solid var(--line);
    background: var(--panel);
    min-height: 0;
  }
  .brand { display: flex; align-items: center; gap: 8px; padding: 0 20px 22px; }
  .slash { width: 7px; height: 24px; background: var(--accent); transform: skewX(-16deg); margin-right: 2px; }
  .logo { font-family: var(--display); font-weight: 800; font-style: italic; font-size: 28px; line-height: 1; letter-spacing: -0.01em; }
  .logo .hl { color: var(--accent); }
  .tagline { font-family: var(--display); font-weight: 600; font-size: 11px; letter-spacing: 0.2em; text-transform: uppercase; color: var(--text-3); margin-left: 6px; margin-top: 4px; }
  .side-cta { margin: 0 14px 22px; }
  .links { display: flex; flex-direction: column; gap: 2px; }
  .nav {
    justify-content: flex-start;
    gap: 14px;
    border: none;
    border-radius: 0;
    background: transparent;
    padding: 0 20px;
    min-height: 40px;
    color: var(--text-2);
    font-size: 15px;
    font-weight: 600;
    letter-spacing: 0.08em;
    box-shadow: inset 3px 0 0 transparent;
  }
  .nav:hover:not(:disabled) { color: var(--text); background: var(--panel-2); border-color: transparent; }
  .nav.on { color: var(--text); background: linear-gradient(to right, var(--accent-soft), transparent 85%); box-shadow: inset 3px 0 0 var(--accent); }
  .nav.on :global(svg) { color: var(--accent); }
  .nav .grow { text-align: left; }
  .count { min-width: 20px; height: 20px; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); font-family: var(--mono); font-size: 11px; font-weight: 600; letter-spacing: 0; }
  .me {
    justify-content: flex-start;
    gap: 12px;
    margin: 0 14px;
    padding: 14px 6px 0;
    border: none;
    border-top: 1px solid var(--line);
    border-radius: 0;
    background: transparent;
    min-height: 0;
    text-transform: none;
    letter-spacing: 0;
    overflow: hidden;
  }
  .me:hover:not(:disabled) { background: transparent; }
  .me:hover .who { color: var(--accent-text); }
  .me .av { width: 32px; height: 32px; font-size: 13px; }
  .me .who { font-size: 14px; overflow: hidden; text-overflow: ellipsis; }
  main {
    overflow: auto;
    padding: 28px 36px 40px;
    min-width: 0;
    background-color: var(--bg);
    background-image: linear-gradient(var(--bg-grid) 1px, transparent 1px), linear-gradient(90deg, var(--bg-grid) 1px, transparent 1px);
    background-size: 44px 44px;
  }
  .page { display: flex; flex-direction: column; gap: 20px; max-width: 1480px; }
  .alert { margin-bottom: 16px; max-width: 1480px; }
  .toast { padding: 4px 4px 4px 12px; }
  @media (max-width: 1150px) {
    .shell { grid-template-columns: 204px minmax(0, 1fr); }
    main { padding: 24px 22px 36px; }
    .side-cta { margin-left: 10px; margin-right: 10px; }
  }
</style>
