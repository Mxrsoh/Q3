<script>
  // Contenu d'un événement absent de ce PC : nom du mod, auteur, version et lien.
  import { openExternal } from '../lib/tauri.js';
  let { status } = $props();
</script>

{#if status && status.missing.length}
  <div class="miss">
    <p class="head"><span class="badge warn">Contenu manquant</span> <span class="muted">À installer pour rouler cet événement :</span></p>
    <ul>
      {#each status.missing as m}
        <li>
          <span class="strong">{m.name}</span>
          <span class="faint">({m.id}{m.layout ? ` · ${m.layout}` : ''})</span>
          {#if m.official}
            <span class="tag">Officiel Kunos · DLC</span>
          {:else}
            <span class="tag mod">Mod</span>
            {#if m.author}<span class="muted">par {m.author}</span>{/if}
            {#if m.version}<span class="faint">v{m.version}</span>{/if}
            {#if m.url}<a class="link" role="button" tabindex="0" onclick={() => openExternal(m.url)} onkeydown={(e) => e.key === 'Enter' && openExternal(m.url)}>Page du mod</a>{/if}
          {/if}
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .miss { border: 1px solid var(--line); border-left: 2px solid var(--warn); border-radius: var(--radius); padding: 10px 12px; background: var(--panel); }
  .head { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  ul { margin: 8px 0 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  li { display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; }
  .strong { font-weight: 500; }
</style>
