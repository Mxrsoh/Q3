<script>
  // Création et modification d'un événement : circuit et voitures choisis dans le contenu
  // installé, conditions identiques à celles de Content Manager.
  import { app, backend, openEvent, loadContent, toast } from '../lib/state.svelte.js';
  import { defaultConditions, CONDITION_PRESETS, GRIP_PRESETS, WEATHER_LABELS, weatherLabel } from '../lib/events.js';
  import Slider from './Slider.svelte';
  import Title from './Title.svelte';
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
  // Les conditions d'un événement existant sont un proxy Svelte : on en prend un instantané.
  let c = $state(structuredClone({ ...defaultConditions(), ...$state.snapshot(ev?.conditions ?? {}) }));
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
  <div class="crumb">
    <button type="button" class="back" onclick={() => (app.editing = null)} title="Retour">←</button>
    <span class="tagx">{ev ? 'Modifier' : 'Nouveau'}</span>
    <span class="path">Événements / {f.name || (ev ? ev.name : 'Nouvel événement')}</span>
    <span class="rule"></span>
  </div>

  <div class="phead">
    <Title text={f.name || (ev ? ev.name : 'Nouvel événement')} />
    <span class="grow"></span>
    {#if err}<span class="err">{err}</span>{/if}
    <button type="submit" class="cta" disabled={busy}>{ev ? 'Enregistrer' : 'Créer'}</button>
  </div>

  <section class="card">
    <header><h2>Général</h2></header>
    <div class="in grid4">
      <div class="field span2"><label for="n">Nom</label><input id="n" bind:value={f.name} placeholder={f.track?.name ?? 'Nom du circuit'} /></div>
      <div class="field">
        <label for="ch">Championnat</label>
        <select id="ch" bind:value={f.championship_id}>
          <option value="">Hors championnat</option>
          {#each app.championships as ch}<option value={ch.id}>{ch.name}</option>{/each}
        </select>
      </div>
      <div class="field"><label for="sm">Session <span class="unit">min</span></label><input id="sm" type="number" min="5" max="600" bind:value={c.session_minutes} /></div>
      <div class="field"><label for="s">Ouverture</label><input id="s" type="datetime-local" bind:value={f.starts} required /></div>
      <div class="field">
        <label for="e">Clôture <span class="unit" class:bad={!(durationH > 0)}>{durationH > 0 ? `${Math.round(durationH)} h` : 'avant l’ouverture'}</span></label>
        <input id="e" type="datetime-local" bind:value={f.ends} required />
      </div>
      <div class="field span2"><label for="no">Notes</label><input id="no" bind:value={f.notes} /></div>
    </div>
  </section>

  {#if !content}
    <div class="alert">
      <span class="grow">{app.contentError || 'Contenu du jeu non chargé.'}</span>
      <button type="button" class="sm" onclick={() => loadContent(true)}>Réessayer</button>
      <button type="button" class="sm ghost" onclick={() => (app.page = 'reglages')}>Réglages</button>
    </div>
  {/if}

  <div class="grid2">
    <section class="card pick">
      <header>
        <h2>Circuit</h2>
        {#if f.track}<span class="sel-name">{[f.track.name, f.track.layout].filter(Boolean).join(' · ')}</span>{/if}
      </header>
      <div class="in tools"><input class="search" placeholder="Rechercher" bind:value={qTrack} /></div>
      <div class="list">
        <table>
          <tbody>
            {#each tracks as t (t.id + '|' + t.layout)}
              <tr class="click" class:sel={isSel(t)} onclick={() => selectTrack(t)}>
                <td class="ck"><input type="radio" name="trk" checked={isSel(t)} tabindex="-1" /></td>
                <td>{t.name}<div class="num faint id">{t.id}{t.layout ? ` · ${t.layout}` : ''}</div></td>
                <td class="r muted">{trackLength(t.length)}</td>
                <td class="tg">{#if t.official}<span class="tag">Officiel</span>{:else}<span class="tag mod">Mod</span>{/if}</td>
              </tr>
            {:else}
              <tr><td class="empty" colspan="4">Aucun circuit.</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>

    <section class="card pick">
      <header>
        <h2>Voitures</h2>
        <span class="num faint small">{f.cars.length} sél.</span>
      </header>
      <div class="in tools row">
        <input class="search grow" placeholder="Rechercher" bind:value={qCar} />
        <select bind:value={carClass} aria-label="Classe">
          <option value="">Toutes classes</option>
          {#each classes as k}<option value={k}>{k}</option>{/each}
        </select>
      </div>
      <div class="list">
        <table>
          <tbody>
            {#each cars as x (x.id)}
              <tr class="click" class:sel={hasCar(x.id)} onclick={() => toggleCar(x)}>
                <td class="ck"><input type="checkbox" checked={hasCar(x.id)} tabindex="-1" /></td>
                <td>{x.name}<div class="num faint id">{x.id}</div></td>
                <td class="r muted">{[x.power, x.weight].filter(Boolean).join(' · ')}</td>
                <td class="tg">{#if x.official}<span class="tag">Officiel</span>{:else}<span class="tag mod" title={x.author}>Mod</span>{/if}</td>
              </tr>
            {:else}
              <tr><td class="empty" colspan="4">Aucune voiture.</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if f.cars.length}
        <div class="in chips">
          {#each f.cars as x}<button type="button" class="sm" onclick={() => toggleCar(x)} title="Retirer">{x.name} ×</button>{/each}
        </div>
      {/if}
    </section>
  </div>

  <section class="card">
    <header>
      <h2>Conditions</h2>
      <div class="seg">
        {#each CONDITION_PRESETS as p}
          <button type="button" class="sm" class:active={activePreset === p.id} title={p.hint} onclick={() => applyPreset(p)}>{p.label}</button>
        {/each}
      </div>
    </header>

    <div class="cols">
      <div class="block">
        <h3>Heure et météo</h3>
        <div class="grid2s">
          <div class="field"><label for="tm">Heure</label><input id="tm" type="time" min="08:00" max="18:00" step="300" bind:value={c.time} /></div>
          <div class="field">
            <label for="tx">Temps</label>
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
          <div class="field"><label for="g3">Tours / +1 %</label><input id="g3" type="number" min="1" max="1000" bind:value={c.grip.lap_gain} oninput={() => (c.grip.preset = 'custom')} /></div>
          <div class="field"><label for="g4">Report <span class="unit">%</span></label><input id="g4" type="number" min="0" max="100" bind:value={c.grip.transfer} oninput={() => (c.grip.preset = 'custom')} /></div>
        </div>
        <div class="field mt">
          <label for="to">Roues hors piste tolérées</label>
          <select id="to" bind:value={c.allowed_tyres_out}>{#each [1, 2, 3] as n}<option value={n}>{n}</option>{/each}</select>
        </div>
        <label class="chk mt"><input type="checkbox" bind:checked={c.penalties} /> Pénalités</label>
      </div>

      <div class="block">
        <h3>Aides</h3>
        <div class="assist">
          <label for="abs">ABS</label>
          <div class="seg" id="abs">{#each [['off', 'Coupé'], ['factory', 'Usine'], ['on', 'Activé']] as [v, l]}<button type="button" class="sm" class:active={c.abs === v} onclick={() => (c.abs = v)}>{l}</button>{/each}</div>
          <label for="tc">TC</label>
          <div class="seg" id="tc">{#each [['off', 'Coupé'], ['factory', 'Usine'], ['on', 'Activé']] as [v, l]}<button type="button" class="sm" class:active={c.tc === v} onclick={() => (c.tc = v)}>{l}</button>{/each}</div>
        </div>
        <div class="field mt"><label for="st">Stabilité</label><Slider id="st" bind:value={c.stability} min={0} max={100} unit="%" /></div>
        <div class="checks mt">
          <label class="chk"><input type="checkbox" bind:checked={c.auto_clutch} /> Embrayage auto</label>
          <label class="chk"><input type="checkbox" bind:checked={c.auto_shifter} /> Boîte auto</label>
          <label class="chk"><input type="checkbox" bind:checked={c.auto_blip} /> Talon-pointe auto</label>
          <label class="chk"><input type="checkbox" bind:checked={c.ideal_line} /> Trajectoire idéale</label>
        </div>
      </div>

      <div class="block">
        <h3>Réalisme</h3>
        <div class="field">
          <label for="fu">Consommation</label>
          <select id="fu" bind:value={c.fuel_rate}>
            <option value={0}>Sans</option>
            {#each [0.5, 1, 2, 3] as m}<option value={m}>× {m}</option>{/each}
          </select>
        </div>
        <div class="field mt">
          <label for="tw">Usure des pneus</label>
          <select id="tw" bind:value={c.tyre_wear}>
            <option value={0}>Sans</option>
            {#each [0.5, 1, 2, 3] as m}<option value={m}>× {m}</option>{/each}
          </select>
        </div>
        <div class="field mt"><label for="dm">Dégâts</label><Slider id="dm" bind:value={c.damage} min={0} max={100} unit="%" /></div>
        <div class="field mt"><label for="sl">Aspiration</label><Slider id="sl" bind:value={c.slipstream} min={0} max={10} step={0.5} unit="×" /></div>
        <div class="checks mt">
          <label class="chk"><input type="checkbox" bind:checked={c.tyre_blankets} /> Couvertures chauffantes</label>
          <label class="chk"><input type="checkbox" bind:checked={c.visual_damage} /> Dégâts visuels</label>
        </div>
      </div>
    </div>
  </section>
</form>

<style>
  .form { display: flex; flex-direction: column; gap: 20px; }
  .crumb { margin-bottom: -4px; }
  .phead { gap: 14px; }
  .err { color: var(--danger); font-size: 13px; }
  .bad { color: var(--danger); }
  .grid4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 14px 16px; }
  .grid2 { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; }
  .grid2s { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .cols { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .block { padding: 18px; min-width: 0; }
  .block + .block { border-left: 1px solid var(--line); }
  .span2 { grid-column: span 2; }
  .block h3 { margin-bottom: 14px; }
  .mt { margin-top: 14px; }
  .checks { display: flex; flex-direction: column; gap: 9px; }
  .assist { display: grid; grid-template-columns: auto 1fr; align-items: center; gap: 10px 12px; }
  .pick { display: flex; flex-direction: column; }
  .sel-name { font-family: var(--display); font-size: 14px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; color: var(--accent-text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tools { padding-bottom: 12px; }
  .search { width: 100%; }
  .list { height: 320px; overflow: auto; border-top: 1px solid var(--line); }
  .list td { padding: 8px 14px; }
  .list td:first-child { padding-left: 18px; }
  .list .ck { width: 1%; }
  .list .tg { width: 1%; text-align: right; }
  .list .r { font-size: 12px; white-space: normal; }
  .list td { white-space: normal; }
  .list .tg { white-space: nowrap; }
  .id { font-size: 11px; margin-top: 1px; }
  .chips { display: flex; gap: 6px; flex-wrap: wrap; border-top: 1px solid var(--line); padding-top: 12px; padding-bottom: 12px; }
  .chips button { text-transform: none; letter-spacing: 0.02em; font-family: var(--font); font-weight: 500; font-size: 12px; }
  @media (max-width: 1300px) {
    .cols { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .block:nth-child(3) { border-left: none; }
    .block:nth-child(n + 3) { border-top: 1px solid var(--line); }
  }
</style>
