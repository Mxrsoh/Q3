<script>
  // Contenu d'un événement absent de ce PC : nom du mod, auteur, version et lien.
  import { openExternal } from '../lib/tauri.js';
  let { status } = $props();
</script>

{#if status && status.missing.length}
  <div class="miss">
    <span class="badge warn">Contenu manquant</span>
    <ul>
      {#each status.missing as m}
        <li>
          <span class="strong">{m.name}</span>
          <span class="num faint small">{m.id}{m.layout ? ` · ${m.layout}` : ''}</span>
          {#if m.official}
            <span class="tag">DLC Kunos</span>
          {:else}
            <span class="tag mod">Mod</span>
            {#if m.author}<span class="muted small">{m.author}</span>{/if}
            {#if m.version}<span class="num faint small">v{m.version}</span>{/if}
            {#if m.url}<a class="link small" role="button" tabindex="0" onclick={() => openExternal(m.url)} onkeydown={(e) => e.key === 'Enter' && openExternal(m.url)}>Page du mod ↗</a>{/if}
          {/if}
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .miss { display: flex; align-items: flex-start; gap: 16px; border: 1px solid var(--line); border-left: 3px solid var(--warn); padding: 10px 14px; background: var(--panel); }
  ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 4px; font-size: 13px; padding-top: 1px; }
  li { display: flex; align-items: baseline; gap: 10px; flex-wrap: wrap; }
</style>
