<script>
  // Bouton Quick Play : choix de la voiture (si plusieurs) et de la livrée, puis lancement.
  import { app, quickPlay, lastChoice } from '../lib/state.svelte.js';
  import { contentStatus, eventStatus } from '../lib/events.js';

  let { ev, compact = false } = $props();

  const status = $derived(contentStatus(ev, app.content));
  const installedCars = $derived(status ? status.cars.filter((c) => c.installed) : ev.cars);
  const prev = lastChoice(ev.id);
  let carId = $state(prev?.car ?? null);
  let skin = $state(prev?.skin ?? '');
  let busy = $state(false);

  $effect(() => {
    if (!installedCars.find((c) => c.id === carId)) carId = installedCars[0]?.id ?? ev.cars[0].id;
  });
  const skins = $derived(installedCars.find((c) => c.id === carId)?.skins ?? []);
  $effect(() => {
    if (skins.length && !skins.includes(skin)) skin = skins[0];
  });

  const closed = $derived(eventStatus(ev, app.now) === 'terminee');
  const blocked = $derived(status && !status.ready);
  const title = $derived(
    blocked ? 'Contenu manquant sur ce PC' : closed ? 'Événement terminé : les tours ne compteront plus' : 'Écrit la session de l’événement et lance Assetto Corsa',
  );

  async function go() {
    busy = true;
    await quickPlay(ev, carId, skin);
    busy = false;
  }
</script>

<div class="qp" class:compact>
  {#if !compact}
    {#if installedCars.length > 1}
      <select bind:value={carId} aria-label="Voiture">
        {#each installedCars as c}<option value={c.id}>{c.name}</option>{/each}
      </select>
    {/if}
    {#if skins.length > 1}
      <select class="skin" bind:value={skin} aria-label="Livrée">
        {#each skins as s}<option value={s}>{s.replace(/_/g, ' ')}</option>{/each}
      </select>
    {/if}
  {/if}
  <button class={compact ? 'primary sm' : 'cta'} onclick={go} disabled={busy || blocked} {title}>
    <span class="play" aria-hidden="true"></span>{busy ? 'Lancement…' : 'Quick Play'}
  </button>
</div>

<style>
  .qp { display: flex; gap: 8px; align-items: center; }
  .qp select { max-width: 220px; min-height: 40px; }
  .qp .skin { font-family: var(--mono); font-size: 12px; }
  .play {
    display: inline-block;
    width: 0;
    height: 0;
    border-left: 8px solid currentColor;
    border-top: 5px solid transparent;
    border-bottom: 5px solid transparent;
  }
  .compact .play { border-left-width: 7px; border-top-width: 4.5px; border-bottom-width: 4.5px; }
</style>
