<script>
  import { app, backend, driverName, isMe } from '../lib/state.svelte.js';
  import { isTauri, call } from '../lib/tauri.js';
  import { combo, dateTime } from '../lib/format.js';
  import { diffSetups } from '../lib/setupIni.js';
  import PageHead from '../components/PageHead.svelte';

  let tab = $state('publies');

  let local = $state([]);
  let localErr = $state(null);
  let publishing = $state(null);
  let notes = $state('');
  let msg = $state(null);
  let picked = $state([]);
  let onlyDiff = $state(true);
  let diff = $state(null);

  async function loadLocal() {
    if (!isTauri) return;
    try {
      local = await call('local_setups', { car: null });
      localErr = null;
    } catch (e) {
      localErr = String(e);
    }
  }
  $effect(() => {
    loadLocal();
  });

  const publishedHashes = $derived(new Set(app.setups.filter((s) => isMe(s.owner_id)).map((s) => s.hash)));

  async function publish(s) {
    try {
      const content = await call('read_setup', { path: s.path });
      await backend.publishSetup({ car: s.car, track: s.track, name: s.name, notes: notes.trim(), content, hash: s.hash });
      msg = { ok: true, text: `« ${s.name} » publié.` };
      publishing = null;
      notes = '';
    } catch (e) {
      msg = { ok: false, text: `Publication impossible : ${e.message || e}` };
    }
  }

  async function install(s) {
    try {
      const content = await backend.setupContent(s);
      const owner = driverName(s.owner_id);
      const name = s.name.toLowerCase().startsWith(owner.toLowerCase()) ? s.name : `${owner} - ${s.name}`;
      const path = await call('install_setup', { car: s.car, track: s.track, name, content });
      msg = { ok: true, text: `Installé : ${path}. Dans AC, chargez « ${name} » depuis le menu Setup.` };
    } catch (e) {
      msg = { ok: false, text: `Installation impossible : ${e.message || e}` };
    }
  }

  async function remove(s) {
    try {
      await backend.deleteSetup(s);
      picked = picked.filter((x) => x !== s.id);
    } catch (e) {
      msg = { ok: false, text: e.message };
    }
  }

  function toggle(id) {
    picked = picked.includes(id) ? picked.filter((x) => x !== id) : [...picked, id].slice(-2);
  }

  $effect(() => {
    const [ia, ib] = picked;
    const sa = app.setups.find((s) => s.id === ia);
    const sb = app.setups.find((s) => s.id === ib);
    if (!sa || !sb) {
      diff = null;
      return;
    }
    Promise.all([backend.setupContent(sa), backend.setupContent(sb)]).then(([ta, tb]) => (diff = { sa, sb, rows: diffSetups(ta, tb) }));
  });

  const shown = $derived(diff ? diff.rows.filter((r) => !onlyDiff || !r.same) : []);
</script>

<PageHead title="Setups">
  {#if tab === 'local' && isTauri}<button class="sm" onclick={loadLocal}>Actualiser</button>{/if}
</PageHead>

{#if msg}
  <div class="alert" class:ok={msg.ok}><span class="grow">{msg.text}</span><button class="ghost sm" onclick={() => (msg = null)}>Fermer</button></div>
{/if}

<div class="tabs">
  <button class="tab" class:on={tab === 'publies'} onclick={() => (tab = 'publies')}>Publiés <span class="n">{app.setups.length}</span></button>
  <button class="tab" class:on={tab === 'local'} onclick={() => (tab = 'local')}>Sur ce PC {#if local.length}<span class="n">{local.length}</span>{/if}</button>
</div>

{#if tab === 'publies'}
  <section class="card">
    {#if app.setups.length}
      <table>
        <thead>
          <tr><th title="Cochez deux setups pour les comparer">Comp.</th><th>Pilote</th><th>Voiture · circuit</th><th>Nom</th><th>Notes</th><th>Publié</th><th></th></tr>
        </thead>
        <tbody>
          {#each app.setups as s (s.id)}
            <tr class:sel={picked.includes(s.id)}>
              <td class="ck"><input type="checkbox" checked={picked.includes(s.id)} onchange={() => toggle(s.id)} title="Comparer" /></td>
              <td><span class="swatch {isMe(s.owner_id) ? 'a' : 'b'}"></span><span class="who">{driverName(s.owner_id)}</span></td>
              <td class="muted cmb">{combo(s.car, s.track)}</td>
              <td class="num strong">{s.name}</td>
              <td class="muted notes" title={s.notes}>{s.notes || '—'}</td>
              <td class="num faint small">{dateTime(s.created_at)}</td>
              <td class="r acts-c">
                <div class="actions">
                  {#if isTauri}<button class="sm" onclick={() => install(s)}>Installer</button>{/if}
                  {#if isMe(s.owner_id)}<button class="ghost sm" onclick={() => remove(s)}>Retirer</button>{/if}
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="empty">Aucun setup publié.</p>
    {/if}
  </section>

  {#if diff}
    <section class="card">
      <header>
        <h2>Comparaison</h2>
        <label class="chk"><input type="checkbox" bind:checked={onlyDiff} /> Différences seulement</label>
      </header>
      <table>
        <thead>
          <tr>
            <th>Paramètre</th>
            <th class="r"><span class="swatch a"></span>{driverName(diff.sa.owner_id)} · {diff.sa.name}</th>
            <th class="r"><span class="swatch b"></span>{driverName(diff.sb.owner_id)} · {diff.sb.name}</th>
            <th class="r">B − A</th>
          </tr>
        </thead>
        <tbody>
          {#each shown as r (r.key)}
            <tr class:dim={r.same}>
              <td>{r.label}</td>
              <td class="r">{r.a}</td>
              <td class="r">{r.b}</td>
              <td class="r" class:gain={!r.same}>{r.delta != null ? (r.delta > 0 ? '+' : '−') + Math.abs(+r.delta.toFixed(3)) : r.same ? '' : 'modifié'}</td>
            </tr>
          {:else}
            <tr><td colspan="4" class="empty">Setups identiques.</td></tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
{:else}
  <section class="card">
    {#if !isTauri}
      <p class="empty">Disponible dans l'application Windows.</p>
    {:else if localErr}
      <div class="in"><div class="alert">{localErr}</div></div>
    {:else if local.length}
      <table>
        <thead><tr><th>Voiture · circuit</th><th>Nom</th><th>Modifié</th><th>État</th><th></th></tr></thead>
        <tbody>
          {#each local as s (s.path)}
            <tr>
              <td class="muted cmb">{combo(s.car, s.track)}</td>
              <td class="num strong">{s.name}</td>
              <td class="num faint small">{dateTime(new Date(s.modified * 1000).toISOString())}</td>
              <td>{#if publishedHashes.has(s.hash)}<span class="badge ok">Publié</span>{:else}<span class="badge">Local</span>{/if}</td>
              <td class="r acts-c">
                {#if publishing === s.path}
                  <div class="actions">
                    <input placeholder="Note" bind:value={notes} />
                    <button class="primary sm" onclick={() => publish(s)}>Publier</button>
                    <button class="ghost sm" onclick={() => (publishing = null)}>Annuler</button>
                  </div>
                {:else if !publishedHashes.has(s.hash)}
                  <button class="sm" onclick={() => ((publishing = s.path), (notes = ''))}>Publier…</button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="empty">Aucun setup trouvé.</p>
    {/if}
  </section>
{/if}

<style>
  .ck { width: 1%; }
  .notes { max-width: 200px; overflow: hidden; text-overflow: ellipsis; }
  .cmb { white-space: normal; min-width: 160px; }
  .acts-c { width: 1%; }
  .actions { display: flex; gap: 6px; justify-content: flex-end; align-items: center; }
  .actions input { width: 170px; }
</style>
