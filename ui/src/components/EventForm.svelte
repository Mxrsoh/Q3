<script>
  // Création et modification d'un événement : circuit et voitures choisis dans le contenu
  // installé, conditions identiques à celles de Content Manager.
  import { app, backend, openEvent, loadContent, toast } from '../lib/state.svelte.js';
  import { defaultConditions, CONDITION_PRESETS, GRIP_PRESETS, WEATHER_LABELS, weatherLabel } from '../lib/events.js';
  import Slider from './Slider.svelte';
  import { trackLength } from '../lib/format.js';

  let { ev = null, championshipId = null } = $props();

  const toLocal = (iso) => {
    const d = new Date(iso);
    const p = (n) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
  };
  const start = new Date();
  start.setMinutes(0, 0, 0);

  let f = $state({
    name: ev?.name ?? '',
    notes: ev?.notes ?? '',
    championship_id: ev?.championship_id ?? championshipId ?? '',
    starts: toLocal(ev?.starts_at ?? start.toISOString()),
    ends: toLocal(ev?.ends_at ?? new Date(start.getTime() + 72 * 3600e3).toISOString()),
    track: ev?.track ? { ...ev.track } : null,
    cars: ev?.cars ? ev.cars.map((c) => ({ ...c })) : [],
  });
  let c = $state(structuredClone({ ...defaultConditions(), ...(ev?.conditions ?? {}) }));
  let qTrack = $state('');
  let qCar = $state('');
  let carClass = $state('');
  let err = $state(null);
  let busy = $state(false);

  const content = $derived(app.content);
  const tracks = $derived(
    (content?.tracks ?? []).filter((t) => !qTrack || `${t.name} ${t.id} ${t.layout} ${t.author}`.toLowerCase().includes(qTrack.toLowerCase())),
  );
  const classes = $derived([...new Set((content?.cars ?? []).map((x) => x.class).filter(Boolean))].sort());
  const cars = $derived(
    (content?.cars ?? [])
      .filter((x) => !carClass || x.class === carClass)
      .filter((x) => !qCar || `${x.name} ${x.brand} ${x.id} ${x.author}`.toLowerCase().includes(qCar.toLowerCase())),
  );
  const weathers = $derived(content?.weathers?.length ? content.weathers : Object.keys(WEATHER_LABELS));
  const durationH = $derived((Date.parse(f.ends) - Date.parse(f.starts)) / 3600e3);
  const isSel = (t) => f.track && f.track.id === t.id && (f.track.layout || '') === (t.layout || '');
  const hasCar = (id) => f.cars.some((x) => x.id === id);

  const pick = (o, keys) => Object.fromEntries(keys.map((k) => [k, o[k] ?? '']));
  function selectTrack(t) {
    f.track = { ...pick(t, ['id', 'layout', 'name', 'author', 'version', 'url', 'length']), official: !!t.official };
    if (!f.name) f.name = t.name;
  }
  function toggleCar(x) {
    if (hasCar(x.id)) f.cars = f.cars.filter((y) => y.id !== x.id);
    else f.cars = [...f.cars, { ...pick(x, ['id', 'name', 'brand', 'author', 'version', 'url']), official: !!x.official }];
  }
  function applyPreset(p) {
    Object.assign(c, p.apply);
  }
  function setGrip(id) {
    const g = GRIP_PRESETS.find((x) => x.id === id);
    if (g) c.grip = { preset: g.id, start: g.start, randomness: g.randomness, lap_gain: g.lap_gain, transfer: g.transfer };
    else c.grip = { ...c.grip, preset: 'custom' };
  }
  const activePreset = $derived(CONDITION_PRESETS.find((p) => Object.entries(p.apply).every(([k, v]) => c[k] === v))?.id ?? null);

  async function save(e) {
    e.preventDefault();
    err = null;
    if (!f.track) return (err = 'Choisissez un circuit.');
    if (!f.cars.length) return (err = 'Choisissez au moins une voiture.');
    if (!(durationH > 0)) return (err = 'La clôture doit être après l’ouverture.');
    busy = true;
    try {
      const row = await backend.saveEvent({
        ...(ev?.id ? { id: ev.id } : {}),
        name: f.name.trim() || f.track.name,
        notes: f.notes.trim(),
        championship_id: f.championship_id || null,
        track: f.track,
        cars: f.cars,
        starts_at: new Date(f.starts).toISOString(),
        ends_at: new Date(f.ends).toISOString(),
        conditions: $state.snapshot(c),
      });
      toast(ev ? 'Événement modifié.' : 'Événement créé.');
      openEvent(row.id);
    } catch (e2) {
      err = e2.message;
    } finally {
      busy = false;
    }
  }
</script>

<form class="form" onsubmit={save}>
  <div class="row top">
    <button type="button" class="ghost" onclick={() => (app.editing = null)}>← Retour</button>
    <h2 class="grow">{ev ? `Modifier « ${ev.name} »` : 'Nouvel événement'}</h2>
    {#if err}<span class="err">{err}</span>{/if}
    <button type="submit" class="cta" disabled={busy}>{ev ? 'Enregistrer' : 'Créer l’événement'}</button>
  </div>

  <section class="card">
    <header><h2>Général</h2></header>
    <div class="grid4">
      <div class="field span2"><label for="n">Nom</label><input id="n" bind:value={f.name} placeholder="Nom du circuit par défaut" /></div>
      <div class="field">
        <label for="ch">Championnat</label>
        <select id="ch" bind:value={f.championship_id}>
          <option value="">Hors championnat</option>
          {#each app.championships as ch}<option value={ch.id}>{ch.name}</option>{/each}
        </select>
      </div>
      <div class="field"><label for="sm">Durée de session <span class="unit">min</span></label><input id="sm" type="number" min="5" max="600" bind:value={c.session_minutes} /></div>
      <div class="field"><label for="s">Ouverture</label><input id="s" type="datetime-local" bind:value={f.starts} required /></div>
      <div class="field">
        <label for="e">Clôture</label><input id="e" type="datetime-local" bind:value={f.ends} required />
        <span class="hint faint">{durationH > 0 ? `Fenêtre de ${Math.round(durationH)} h` : 'Clôture avant l’ouverture'}</span>
      </div>
      <div class="field span2"><label for="no">Notes</label><input id="no" bind:value={f.notes} placeholder="Facultatif" /></div>
    </div>
  </section>

  {#if !content}
    <div class="alert">
      {app.contentError || 'Contenu du jeu non chargé.'}
      <button type="button" class="ghost" onclick={() => loadContent(true)}>Réessayer</button>
      <button type="button" class="ghost" onclick={() => (app.page = 'reglages')}>Réglages</button>
    </div>
  {/if}

  <div class="grid2">
    <section class="card pick">
      <header>
        <h2>Circuit</h2>
        {#if f.track}<span class="sel-name">{[f.track.name, f.track.layout].filter(Boolean).join(' · ')}</span>{/if}
      </header>
      <input class="search" placeholder="Rechercher un circuit, une configuration, un auteur" bind:value={qTrack} />
      <div class="list">
        <table>
          <tbody>
            {#each tracks as t (t.id + '|' + t.layout)}
              <tr class="click" class:sel={isSel(t)} onclick={() => selectTrack(t)}>
                <td><input type="radio" name="trk" checked={isSel(t)} tabindex="-1" /></td>
                <td>{t.name}<div class="faint small">{t.id}{t.layout ? ` · ${t.layout}` : ''}</div></td>
                <td class="r muted">{trackLength(t.length)}</td>
                <td class="r">{#if t.official}<span class="tag">Officiel</span>{:else}<span class="tag mod">Mod</span>{/if}</td>
              </tr>
            {:else}
              <tr><td class="empty" colspan="4">Aucun circuit trouvé.</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>

    <section class="card pick">
      <header>
        <h2>Voitures</h2>
        <span class="faint small">{f.cars.length} sélectionnée{f.cars.length > 1 ? 's' : ''} · chacun choisit la sienne au Quick Play</span>
      </header>
      <div class="row">
        <input class="search grow" placeholder="Rechercher une voiture, une marque, un auteur" bind:value={qCar} />
        <select bind:value={carClass}>
          <option value="">Toutes classes</option>
          {#each classes as k}<option value={k}>{k}</option>{/each}
        </select>
      </div>
      <div class="list">
        <table>
          <tbody>
            {#each cars as x (x.id)}
              <tr class="click" class:sel={hasCar(x.id)} onclick={() => toggleCar(x)}>
                <td><input type="checkbox" checked={hasCar(x.id)} tabindex="-1" /></td>
                <td>{x.name}<div class="faint small">{x.id}</div></td>
                <td class="muted small">{[x.power, x.weight].filter(Boolean).join(' · ')}</td>
                <td class="r">{#if x.official}<span class="tag">Officiel</span>{:else}<span class="tag mod" title={x.author}>Mod</span>{/if}</td>
              </tr>
            {:else}
              <tr><td class="empty" colspan="4">Aucune voiture trouvée.</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if f.cars.length}
        <div class="chips">
          {#each f.cars as x}<button type="button" class="chip" onclick={() => toggleCar(x)} title="Retirer">{x.name} ×</button>{/each}
        </div>
      {/if}
    </section>
  </div>

  <section class="card">
    <header>
      <h2>Conditions</h2>
      <div class="row">
        <span class="faint small">Préréglage</span>
        <div class="seg">
          {#each CONDITION_PRESETS as p}
            <button type="button" class:active={activePreset === p.id} title={p.hint} onclick={() => applyPreset(p)}>{p.label}</button>
          {/each}
        </div>
      </div>
    </header>

    <div class="cols3">
      <div class="block">
        <h3>Heure et météo</h3>
        <div class="grid2s">
          <div class="field"><label for="tm">Heure</label><input id="tm" type="time" min="08:00" max="18:00" step="300" bind:value={c.time} /></div>
          <div class="field">
            <label for="tx">Écoulement du temps</label>
            <select id="tx" bind:value={c.time_mult}>{#each [1, 2, 4, 8, 16] as m}<option value={m}>× {m}</option>{/each}</select>
          </div>
          <div class="field span2">
            <label for="w">Météo</label>
            <select id="w" bind:value={c.weather}>{#each weathers as w}<option value={w}>{weatherLabel(w)}</option>{/each}</select>
          </div>
          <div class="field"><label for="ta">Air <span class="unit">°C</span></label><input id="ta" type="number" min="-10" max="45" bind:value={c.ambient} /></div>
          <div class="field"><label for="tr">Piste <span class="unit">°C</span></label><input id="tr" type="number" min="-10" max="65" bind:value={c.road} /></div>
          <div class="field"><label for="wm">Vent mini <span class="unit">km/h</span></label><input id="wm" type="number" min="0" max="80" bind:value={c.wind_min} /></div>
          <div class="field"><label for="wx">Vent maxi <span class="unit">km/h</span></label><input id="wx" type="number" min="0" max="80" bind:value={c.wind_max} /></div>
          <div class="field span2"><label for="wd">Direction du vent</label><Slider id="wd" bind:value={c.wind_dir} min={0} max={359} unit="°" /></div>
        </div>
      </div>

      <div class="block">
        <h3>Piste</h3>
        <div class="field">
          <label for="gp">Adhérence</label>
          <select id="gp" value={c.grip.preset} onchange={(e) => setGrip(e.currentTarget.value)}>
            {#each GRIP_PRESETS as g}<option value={g.id}>{g.label} ({g.start} %)</option>{/each}
            <option value="custom">Personnalisée</option>
          </select>
        </div>
        <div class="grid2s mt">
          <div class="field"><label for="g1">Départ <span class="unit">%</span></label><input id="g1" type="number" min="80" max="100" bind:value={c.grip.start} oninput={() => (c.grip.preset = 'custom')} /></div>
          <div class="field"><label for="g2">Variabilité <span class="unit">%</span></label><input id="g2" type="number" min="0" max="10" bind:value={c.grip.randomness} oninput={() => (c.grip.preset = 'custom')} /></div>
          <div class="field"><label for="g3">Tours pour +1 %</label><input id="g3" type="number" min="1" max="1000" bind:value={c.grip.lap_gain} oninput={() => (c.grip.preset = 'custom')} /></div>
          <div class="field"><label for="g4">Report <span class="unit">%</span></label><input id="g4" type="number" min="0" max="100" bind:value={c.grip.transfer} oninput={() => (c.grip.preset = 'custom')} /></div>
        </div>
        <div class="field mt">
          <label for="to">Roues hors piste tolérées</label>
          <select id="to" bind:value={c.allowed_tyres_out}>{#each [1, 2, 3] as n}<option value={n}>{n}</option>{/each}</select>
          <span class="hint faint">Au-delà, le tour est invalidé (règle AC : 2).</span>
        </div>
        <label class="row chk mt"><input type="checkbox" bind:checked={c.penalties} /> Pénalités (coupes de piste)</label>
      </div>

      <div class="block">
        <h3>Aides</h3>
        <div class="assist">
          <span>ABS</span>
          <div class="seg">{#each [['off', 'Coupé'], ['factory', 'Usine'], ['on', 'Activé']] as [v, l]}<button type="button" class:active={c.abs === v} onclick={() => (c.abs = v)}>{l}</button>{/each}</div>
          <span>Antipatinage</span>
          <div class="seg">{#each [['off', 'Coupé'], ['factory', 'Usine'], ['on', 'Activé']] as [v, l]}<button type="button" class:active={c.tc === v} onclick={() => (c.tc = v)}>{l}</button>{/each}</div>
        </div>
        <div class="field mt"><label for="st">Contrôle de stabilité</label><Slider id="st" bind:value={c.stability} min={0} max={100} unit="%" /></div>
        <div class="checks mt">
          <label class="row chk"><input type="checkbox" bind:checked={c.auto_clutch} /> Embrayage automatique</label>
          <label class="row chk"><input type="checkbox" bind:checked={c.auto_shifter} /> Boîte automatique</label>
          <label class="row chk"><input type="checkbox" bind:checked={c.auto_blip} /> Talon-pointe automatique</label>
          <label class="row chk"><input type="checkbox" bind:checked={c.ideal_line} /> Trajectoire idéale</label>
        </div>
        <p class="hint faint mt">Chaque pilote peut rouler avec moins d'aides, jamais avec plus.</p>
      </div>
    </div>

    <div class="block real">
      <h3>Voiture et réalisme</h3>
      <div class="grid4">
        <div class="field">
          <label for="fu">Consommation d'essence</label>
          <select id="fu" bind:value={c.fuel_rate}>
            <option value={0}>Sans consommation</option>
            {#each [0.5, 1, 2, 3] as m}<option value={m}>× {m}{m === 1 ? ' (réaliste)' : ''}</option>{/each}
          </select>
        </div>
        <div class="field">
          <label for="tw">Usure des pneus</label>
          <select id="tw" bind:value={c.tyre_wear}>
            <option value={0}>Sans usure</option>
            {#each [0.5, 1, 2, 3] as m}<option value={m}>× {m}{m === 1 ? ' (réaliste)' : ''}</option>{/each}
          </select>
        </div>
        <div class="field"><label for="dm">Dégâts mécaniques</label><Slider id="dm" bind:value={c.damage} min={0} max={100} unit="%" /></div>
        <div class="field"><label for="sl">Aspiration</label><Slider id="sl" bind:value={c.slipstream} min={0} max={10} step={0.5} unit="×" /></div>
      </div>
      <div class="row wrap mt">
        <label class="row chk"><input type="checkbox" bind:checked={c.tyre_blankets} /> Couvertures chauffantes</label>
        <label class="row chk"><input type="checkbox" bind:checked={c.visual_damage} /> Dégâts visuels</label>
      </div>
      <p class="hint faint mt">
        Q3 relève ces réglages dans le jeu à chaque tour : un tour roulé avec d'autres valeurs (usure, consommation, dégâts, aides en plus, températures) est marqué
        « Non conforme » et ne compte pas.
      </p>
    </div>
  </section>
</form>

<style>
  .form { display: flex; flex-direction: column; gap: 16px; }
  .top { gap: 12px; }
  .err { color: var(--danger); font-size: 13px; }
  .grid4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px 16px; }
  .grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  .grid2s { display: grid; grid-template-columns: 1fr 1fr; gap: 10px 12px; }
  .cols3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 24px; }
  .span2 { grid-column: span 2; }
  .block h3 { margin-bottom: 10px; }
  .real { margin-top: 22px; padding-top: 18px; border-top: 1px solid var(--line-2); }
  .hint { font-size: 11px; line-height: 1.35; }
  .mt { margin-top: 12px; }
  .chk { font-size: 13px; color: var(--text-2); gap: 6px; }
  .checks { display: flex; flex-direction: column; gap: 6px; }
  .wrap { flex-wrap: wrap; gap: 18px; }
  .assist { display: grid; grid-template-columns: auto 1fr; align-items: center; gap: 8px 12px; font-size: 13px; color: var(--text-2); }
  .pick { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .pick header { margin-bottom: 0; }
  .sel-name { font-size: 13px; font-weight: 500; color: var(--accent); }
  .search { width: 100%; }
  .list { height: 300px; overflow: auto; border: 1px solid var(--line-2); border-radius: var(--radius); }
  .list td { padding: 6px 10px; }
  .list .click { cursor: pointer; }
  .list .click:hover td { background: var(--panel-2); }
  .small { font-size: 11px; }
  .chips { display: flex; gap: 6px; flex-wrap: wrap; }
  .chips .chip { cursor: pointer; padding: 1px 8px; font-weight: 400; }
</style>
