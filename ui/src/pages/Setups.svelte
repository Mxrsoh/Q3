<script>
  import { app, backend, driverName, isMe } from '../lib/state.svelte.js';
  import { isTauri, call } from '../lib/tauri.js';
  import { combo, dateTime } from '../lib/format.js';
  import { diffSetups } from '../lib/setupIni.js';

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

{#if msg}
  <div class="alert" class:okmsg={msg.ok}>{msg.text} <button class="ghost" onclick={() => (msg = null)}>Fermer</button></div>
{/if}

<section class="card">
  <header>
    <h2>Setups publiés</h2>
    <span class="faint small">Cochez deux setups pour les comparer</span>
  </header>
  {#if app.setups.length}
    <table>
      <thead>
        <tr><th></th><th>Pilote</th><th>Voiture · circuit</th><th>Nom</th><th>Notes</th><th>Publié</th><th></th></tr>
      </thead>
      <tbody>
        {#each app.setups as s (s.id)}
          <tr class:sel={picked.includes(s.id)}>
            <td><input type="checkbox" checked={picked.includes(s.id)} onchange={() => toggle(s.id)} /></td>
            <td><span class="swatch {isMe(s.owner_id) ? 'a' : 'b'}"></span>{driverName(s.owner_id)}</td>
            <td class="muted">{combo(s.car, s.track)}</td>
            <td class="strong">{s.name}</td>
            <td class="muted notes" title={s.notes}>{s.notes || '—'}</td>
            <td class="muted">{dateTime(s.created_at)}</td>
            <td class="r">
              <div class="actions">
                {#if isTauri}<button onclick={() => install(s)}>Installer dans AC</button>{/if}
                {#if isMe(s.owner_id)}<button class="ghost" onclick={() => remove(s)}>Retirer</button>{/if}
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
      <label class="row chk"><input type="checkbox" bind:checked={onlyDiff} /> Différences seulement</label>
    </header>
    <table>
      <thead>
        <tr>
          <th>Paramètre</th>
          <th class="r"><span class="swatch a"></span>{driverName(diff.sa.owner_id)} · {diff.sa.name}</th>
          <th class="r"><span class="swatch b"></span>{driverName(diff.sb.owner_id)} · {diff.sb.name}</th>
          <th class="r">Écart (B − A)</th>
        </tr>
      </thead>
      <tbody>
        {#each shown as r (r.key)}
          <tr class:dim={r.same}>
            <td>{r.label}</td>
            <td class="r">{r.a}</td>
            <td class="r">{r.b}</td>
            <td class="r" class:chg={!r.same}>{r.delta != null ? (r.delta > 0 ? '+' : '−') + Math.abs(+r.delta.toFixed(3)) : r.same ? '' : 'modifié'}</td>
          </tr>
        {:else}
          <tr><td colspan="4" class="empty">Setups identiques.</td></tr>
        {/each}
      </tbody>
    </table>
    <p class="faint small foot">Valeurs brutes du fichier (crans ou unités du jeu, selon la voiture).</p>
  </section>
{/if}

<section class="card">
  <header>
    <h2>Mes setups sur ce PC</h2>
    {#if isTauri}<button class="ghost" onclick={loadLocal}>Actualiser</button>{/if}
  </header>
  {#if !isTauri}
    <p class="empty">Disponible dans l'application Windows.</p>
  {:else if localErr}
    <div class="alert">{localErr}</div>
  {:else if local.length}
    <table>
      <thead><tr><th>Voiture · circuit</th><th>Nom</th><th>Modifié</th><th>État</th><th></th></tr></thead>
      <tbody>
        {#each local as s (s.path)}
          <tr>
            <td class="muted">{combo(s.car, s.track)}</td>
            <td class="strong">{s.name}</td>
            <td class="muted">{dateTime(new Date(s.modified * 1000).toISOString())}</td>
            <td>{#if publishedHashes.has(s.hash)}<span class="badge ok">Publié</span>{:else}<span class="badge">Local</span>{/if}</td>
            <td class="r">
              {#if publishing === s.path}
                <div class="row pub">
                  <input placeholder="Note (ex. aileron +1, pressions −0,5 psi)" bind:value={notes} />
                  <button class="primary" onclick={() => publish(s)}>Publier</button>
                  <button class="ghost" onclick={() => (publishing = null)}>Annuler</button>
                </div>
              {:else if !publishedHashes.has(s.hash)}
                <button onclick={() => ((publishing = s.path), (notes = ''))}>Publier…</button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <p class="empty">Aucun setup trouvé. Enregistrez un setup dans AC (menu Setup, « Save ») puis actualisez.</p>
  {/if}
</section>

<style>
  .small { font-size: 12px; }
  .strong { font-weight: 500; }
  .notes { max-width: 280px; overflow: hidden; text-overflow: ellipsis; }
  .actions { display: flex; gap: 6px; justify-content: flex-end; }
  .chk { font-size: 13px; color: var(--text-2); gap: 6px; }
  td.chg { color: var(--accent); }
  .pub { justify-content: flex-end; }
  .pub input { width: 300px; }
  .okmsg { border-left-color: var(--ok); }
  .alert { display: flex; justify-content: space-between; align-items: center; gap: 12px; white-space: normal; }
  .foot { margin-top: 10px; }
</style>
