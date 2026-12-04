// Accès aux données partagées. Deux implémentations de la même interface :
// - Supabase (en ligne), si VITE_SUPABASE_URL et VITE_SUPABASE_ANON_KEY sont fournis ;
// - démonstration (hors ligne), alimentée par le simulateur et les tours locaux.

import { createClient } from '@supabase/supabase-js';
import { isTauri, call, gunzipJson } from './tauri.js';
import { defaultConditions } from './events.js';

const URL_ = import.meta.env.VITE_SUPABASE_URL;
const KEY = import.meta.env.VITE_SUPABASE_ANON_KEY;

export function createBackend() {
  return URL_ && KEY ? supabaseBackend() : demoBackend();
}

const telemetryCache = new Map();

async function localTelemetry(id) {
  if (!isTauri) return null;
  try {
    const buf = await call('lap_telemetry_gz', { id });
    return await gunzipJson(buf);
  } catch {
    return null;
  }
}

const outlineCache = new Map();

/** Axe et largeur du circuit, lus dans le dossier d'Assetto Corsa de ce PC (null si absent). */
async function localOutline(lap) {
  if (!isTauri || !lap?.track) return null;
  const key = `${lap.track}/${lap.layout || ''}`;
  if (!outlineCache.has(key)) {
    outlineCache.set(key, call('track_outline', { track: lap.track, layout: lap.layout || '' }).catch(() => null));
  }
  return outlineCache.get(key);
}

/** Colonnes envoyées pour un tour (le fichier local contient aussi des champs internes). */
function lapRow(l, telemetryPath) {
  return {
    id: l.id,
    car: l.car,
    track: l.track,
    layout: l.layout || '',
    lap_number: l.lap_number,
    lap_time_ms: l.lap_time_ms,
    sectors_ms: l.sectors_ms,
    valid: l.valid,
    invalid_reason: l.invalid_reason,
    kind: l.kind,
    recorded_at: l.recorded_at,
    track_length_m: l.track_length_m,
    air_temp: l.air_temp,
    road_temp: l.road_temp,
    grip: l.grip,
    setup_name: l.setup_name,
    setup_hash: l.setup_hash,
    setup_inferred: l.setup_inferred,
    has_telemetry: !!telemetryPath,
    telemetry_path: telemetryPath,
    source: l.source,
    app_version: l.app_version,
    event_id: l.event_id ?? null,
    session_id: l.session_id ?? null,
    conditions: l.conditions ?? {},
  };
}

// ---------------------------------------------------------------------------
// Supabase
// ---------------------------------------------------------------------------
function supabaseBackend() {
  const sb = createClient(URL_, KEY, { auth: { persistSession: true, autoRefreshToken: true } });
  let userId = null;

  const ok = ({ data, error }) => {
    if (error) throw new Error(error.message);
    return data;
  };

  return {
    mode: 'supabase',

    async currentUser() {
      const { data } = await sb.auth.getSession();
      userId = data.session?.user?.id ?? null;
      return data.session?.user ?? null;
    },
    onAuth(cb) {
      const { data } = sb.auth.onAuthStateChange((_e, session) => {
        userId = session?.user?.id ?? null;
        cb(session?.user ?? null);
      });
      return () => data.subscription.unsubscribe();
    },
    async signIn(email, password) {
      const { data, error } = await sb.auth.signInWithPassword({ email, password });
      if (error) throw new Error(error.message === 'Invalid login credentials' ? 'E-mail ou mot de passe incorrect' : error.message);
      userId = data.user.id;
      return data.user;
    },
    /** Création de compte depuis l'appli (sert à synchroniser les données de chacun). */
    async signUp(email, password, pseudo) {
      const { data, error } = await sb.auth.signUp({ email, password, options: { data: { pseudo } } });
      if (error) {
        const m = error.message || '';
        if (/already registered/i.test(m)) throw new Error('Un compte existe déjà avec cet e-mail : connecte-toi.');
        if (/password/i.test(m)) throw new Error('Mot de passe trop court (6 caractères minimum).');
        throw new Error(m);
      }
      if (!data.session) throw new Error('Compte créé, mais la confirmation par e-mail est activée dans Supabase : l’organisateur doit la désactiver.');
      userId = data.user.id;
      return data.user;
    },
    async signOut() {
      await sb.auth.signOut();
      userId = null;
    },

    async loadAll() {
      const [profiles, laps, setups, events, championships] = await Promise.all([
        sb.from('profiles').select('*').order('created_at'),
        sb.from('laps').select('*').order('recorded_at', { ascending: false }).limit(10000),
        sb.from('setups').select('*').order('created_at', { ascending: false }),
        sb.from('events').select('*').order('starts_at', { ascending: false }),
        sb.from('championships').select('*').order('created_at', { ascending: false }),
      ]).then((r) => r.map(ok));
      return { profiles, laps, setups, events, championships };
    },

    async telemetry(lap) {
      if (telemetryCache.has(lap.id)) return telemetryCache.get(lap.id);
      let t = lap.driver_id === userId ? await localTelemetry(lap.id) : null;
      if (!t && lap.telemetry_path) {
        const blob = ok(await sb.storage.from('telemetry').download(lap.telemetry_path));
        t = await gunzipJson(blob);
      }
      if (t) telemetryCache.set(lap.id, t);
      return t;
    },

    trackOutline: localOutline,

    /** Envoie un tour de la file locale (télémétrie d'abord, puis la ligne). */
    async uploadLap(stored, gz) {
      let path = null;
      if (gz && stored.has_telemetry) {
        path = `${userId}/${stored.id}.json.gz`;
        const { error } = await sb.storage
          .from('telemetry')
          .upload(path, new Blob([gz], { type: 'application/gzip' }), { upsert: true, contentType: 'application/gzip' });
        if (error) throw new Error(error.message);
      }
      ok(await sb.from('laps').upsert(lapRow(stored, path), { onConflict: 'id', ignoreDuplicates: true }));
    },

    async publishSetup({ car, track, name, notes, content, hash }) {
      const path = `${userId}/${car}/${track}/${hash}.ini`;
      const { error } = await sb.storage
        .from('setups')
        .upload(path, new Blob([content], { type: 'text/plain' }), { upsert: true, contentType: 'text/plain' });
      if (error) throw new Error(error.message);
      return ok(
        await sb
          .from('setups')
          .upsert({ car, track, name, notes, hash, storage_path: path }, { onConflict: 'owner_id,hash' })
          .select()
          .single(),
      );
    },
    async setupContent(setup) {
      const blob = ok(await sb.storage.from('setups').download(setup.storage_path));
      return blob.text();
    },
    async deleteSetup(setup) {
      ok(await sb.from('setups').delete().eq('id', setup.id));
      await sb.storage.from('setups').remove([setup.storage_path]);
    },

    async saveEvent(ev) {
      const { id, created_by, created_at, ...rest } = ev;
      return ok(id ? await sb.from('events').update(rest).eq('id', id).select().single() : await sb.from('events').insert(rest).select().single());
    },
    async deleteEvent(id) {
      ok(await sb.from('events').delete().eq('id', id));
    },
    async saveChampionship(c) {
      const { id, ...rest } = c;
      return ok(
        id ? await sb.from('championships').update(rest).eq('id', id).select().single() : await sb.from('championships').insert(rest).select().single(),
      );
    },
    async deleteChampionship(id) {
      ok(await sb.from('championships').delete().eq('id', id));
    },
    async updatePseudo(pseudo) {
      ok(await sb.from('profiles').update({ pseudo }).eq('id', userId));
    },

    /** Prévient à chaque changement dans une table partagée. */
    subscribe(onChange) {
      const ch = sb.channel('q3-changes');
      for (const table of ['laps', 'setups', 'events', 'championships', 'profiles']) {
        ch.on('postgres_changes', { event: '*', schema: 'public', table }, (p) => onChange(table, p));
      }
      ch.subscribe();
      return () => sb.removeChannel(ch);
    },

    /** Requête légère au lancement : garde le projet actif. */
    async ping() {
      await sb.rpc('ping');
    },
  };
}

// ---------------------------------------------------------------------------
// Démonstration
// ---------------------------------------------------------------------------
const DEMO_SETUP = (wing, bias, pf, pr, arb) => `[CAR]
MODEL=ks_porsche_911_gt3_r_2016
[TYRES]
VALUE=1
[PRESSURE_LF]
VALUE=${pf}
[PRESSURE_RF]
VALUE=${pf}
[PRESSURE_LR]
VALUE=${pr}
[PRESSURE_RR]
VALUE=${pr}
[WING_1]
VALUE=${wing}
[FRONT_BIAS]
VALUE=${bias}
[ARB_FRONT]
VALUE=${arb}
[ARB_REAR]
VALUE=3
[CAMBER_LF]
VALUE=-35
[CAMBER_RF]
VALUE=-35
[TOE_OUT_LF]
VALUE=8
[TOE_OUT_RF]
VALUE=8
[FUEL]
VALUE=30
`;

const kunos = (id, name) => ({ id, name, author: 'Kunos Simulazioni', version: '', url: '', official: true });
export const DEMO_CARS = {
  gt3r: { ...kunos('ks_porsche_911_gt3_r_2016', 'Porsche 911 GT3 R 2016'), brand: 'Porsche' },
  mx5: { ...kunos('ks_mazda_mx5_cup', 'Mazda MX-5 Cup'), brand: 'Mazda' },
  // Mod fictif, absent du contenu de démonstration : illustre un contenu manquant.
  lmp: { id: 'q3demo_lmp_2026', name: 'Prototype LMP (démo)', brand: 'Q3', author: 'Auteur du mod (démo)', version: '1.4', url: 'https://example.org/mod-lmp', official: false },
};
export const DEMO_TRACKS = {
  q3: { id: 'q3_demo', layout: '', name: 'Circuit de démonstration Q3', author: 'Q3', version: '1.0', url: '', official: false, length: '3821' },
  spa: { ...kunos('spa', 'Spa-Francorchamps'), layout: '', length: '7004' },
  vallelunga: { ...kunos('ks_vallelunga', 'Vallelunga Extended'), layout: 'extended_circuit', length: '4085' },
  brands: { ...kunos('ks_brands_hatch', 'Brands Hatch GP'), layout: 'gp', length: '3908' },
};

/** Contenu installé simulé (hors application). */
export const DEMO_CONTENT = {
  install_dir: 'C:\\Program Files (x86)\\Steam\\steamapps\\common\\assettocorsa',
  cars: [
    { ...DEMO_CARS.gt3r, class: 'race', skins: ['00_official', '01_martini', '02_white'], power: '500bhp', weight: '1220kg' },
    { ...DEMO_CARS.mx5, class: 'race', skins: ['00_red', '01_blue'], power: '160bhp', weight: '1050kg' },
    { ...kunos('ks_ferrari_488_gt3', 'Ferrari 488 GT3'), brand: 'Ferrari', class: 'race', skins: ['00_rosso'], power: '600bhp', weight: '1260kg' },
    { ...kunos('bmw_m3_e30', 'BMW M3 E30'), brand: 'BMW', class: 'street', skins: ['white'], power: '215bhp', weight: '1200kg' },
    { id: 'q3demo_gt4_2026', name: 'GT4 Evo (démo)', brand: 'Q3', class: 'race', author: 'Autre moddeur (démo)', version: '0.9', url: 'https://example.org/mod-gt4', official: false, skins: ['grey'], power: '450bhp', weight: '1400kg' },
  ],
  tracks: [
    { ...DEMO_TRACKS.q3, country: 'France', pitboxes: '20' },
    { ...DEMO_TRACKS.spa, country: 'Belgique', pitboxes: '24' },
    { ...kunos('ks_vallelunga', 'Vallelunga Club'), layout: 'club_circuit', length: '1750', country: 'Italie', pitboxes: '20' },
    { ...DEMO_TRACKS.vallelunga, country: 'Italie', pitboxes: '30' },
    { ...DEMO_TRACKS.brands, country: 'Royaume-Uni', pitboxes: '24' },
    { ...kunos('ks_brands_hatch', 'Brands Hatch Indy'), layout: 'indy', length: '1929', country: 'Royaume-Uni', pitboxes: '24' },
    { ...kunos('monza', 'Monza'), layout: '', length: '5793', country: 'Italie', pitboxes: '30' },
  ],
  weathers: ['1_heavy_fog', '2_light_fog', '3_clear', '4_mid_clear', '5_light_clouds', '6_mid_clouds', '7_heavy_clouds'],
};

/**
 * Le simulateur roule sur l'axe du circuit : pour la démonstration, chaque pilote reçoit sa
 * propre trajectoire (corde plus ou moins serrée, point de corde plus ou moins tardif) et le
 * circuit une largeur de piste.
 */
function demoLines(demo, me) {
  const any = Object.values(demo.telemetry)[0];
  const half = 7;
  const outline = any
    ? { x: any.x.filter((_, i) => i % 2 === 0), z: any.z.filter((_, i) => i % 2 === 0) }
    : null;
  if (outline) {
    outline.left = outline.x.map(() => half);
    outline.right = outline.x.map(() => half);
  }
  const owner = Object.fromEntries(demo.laps.map((l) => [l.id, l.driver_id]));
  const telemetry = {};
  for (const [id, t] of Object.entries(demo.telemetry)) {
    const mine = owner[id] === me;
    const seed = [...id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % 1000 / 1000;
    telemetry[id] = racingLine(t, mine ? 5.4 : 4.6, mine ? 4 : 14, 0.35 + seed * 0.4);
  }
  return { telemetry, outline };
}

function racingLine(t, amp, lagM, wobble) {
  const n = t.x.length;
  const step = t.step_m || 2;
  const head = t.x.map((_, i) => {
    const j = Math.min(n - 1, i + 1);
    const k = Math.max(0, i - 1);
    return Math.atan2(t.z[j] - t.z[k], t.x[j] - t.x[k]);
  });
  const curv = head.map((_, i) => {
    let dh = head[Math.min(n - 1, i + 1)] - head[Math.max(0, i - 1)];
    dh = Math.atan2(Math.sin(dh), Math.cos(dh));
    return dh / (2 * step);
  });
  const smooth = (arr, w) => arr.map((_, i) => {
    let s = 0;
    let c = 0;
    for (let k = -w; k <= w; k++) {
      const j = i + k;
      if (j >= 0 && j < n) {
        s += arr[j];
        c++;
      }
    }
    return s / c;
  });
  const near = smooth(curv, Math.round(25 / step));
  const wide = smooth(curv, Math.round(90 / step));
  const lag = Math.round(lagM / step);
  const x = [];
  const z = [];
  for (let i = 0; i < n; i++) {
    const j = Math.max(0, i - lag);
    // Corde à l'intérieur, entrée et sortie vers l'extérieur.
    const off = Math.max(-6.3, Math.min(6.3, amp * Math.tanh(near[j] * 90) - amp * 0.55 * Math.tanh(wide[j] * 60) + wobble * Math.sin(i * step / 140)));
    x.push(+(t.x[i] - Math.sin(head[i]) * off).toFixed(1));
    z.push(+(t.z[i] + Math.cos(head[i]) * off).toFixed(1));
  }
  return { ...t, x, z };
}

function demoBackend() {
  let data = null;
  const listeners = new Set();
  const me = '00000000-0000-4000-8000-000000000001';
  const emit = (table) => listeners.forEach((cb) => cb(table));

  async function load() {
    if (data) return data;
    const demo = (await import('./demo/demo-data.json')).default;
    const now = Date.now();
    const t0 = Math.min(...demo.laps.map((l) => Date.parse(l.recorded_at)));
    const laps = demo.laps.map((l) => ({ ...l, source: 'assetto-corsa', setup_name: l.driver_id === me ? 'Marceau_v3' : 'Ami_v2', setup_inferred: true, event_id: l.driver_id === me ? 'e2' : null }));

    // Manche terminée sur une autre combinaison (temps seuls, sans télémétrie).
    const pastStart = now - 9 * 86400e3;
    const past = [];
    const times = { [me]: [91844, 91702, 91950, 92310], '00000000-0000-4000-8000-000000000002': [91655, 91990, 91702, 91731] };
    for (const [id, ts] of Object.entries(times)) {
      ts.forEach((t, i) =>
        past.push({
          id: crypto.randomUUID(),
          driver_id: id,
          car: 'ks_porsche_911_gt3_r_2016',
          track: 'ks_vallelunga',
          layout: 'extended_circuit',
          lap_number: i + 2,
          lap_time_ms: t,
          sectors_ms: [Math.round(t * 0.34), Math.round(t * 0.37), t - Math.round(t * 0.34) - Math.round(t * 0.37)],
          valid: i !== 3 || id === me,
          invalid_reason: i !== 3 || id === me ? null : 'Coupe de piste',
          kind: 'flying',
          recorded_at: new Date(pastStart + (id === me ? 3 : 30) * 3600e3 + i * 95e3).toISOString(),
          has_telemetry: false,
          source: 'assetto-corsa',
          setup_name: null,
        }),
      );
    }

    const champ = { id: 'c0000000-0000-4000-8000-000000000001', name: 'Hiver 2026', points: [25, 18], created_at: new Date(pastStart).toISOString() };
    const ami = '00000000-0000-4000-8000-000000000002';
    // Un tour de l'ami roulé avec les dégâts activés : non conforme à l'événement.
    const bad = laps.filter((l) => l.driver_id === ami && l.kind === 'flying' && l.valid).sort((a, b) => a.lap_time_ms - b.lap_time_ms)[1];
    if (bad) bad.conditions = { ...bad.conditions, damage: 1 };
    const cond = (over = {}) => ({ ...defaultConditions(), ...over });
    data = {
      profiles: demo.drivers.map((d) => ({ id: d.id, pseudo: d.pseudo })),
      laps: [...laps, ...past],
      setups: [
        { id: 's1', owner_id: me, car: 'ks_porsche_911_gt3_r_2016', track: 'q3_demo', name: 'Marceau_v3', notes: 'Aileron +1, pressions avant −0,5 psi', hash: 'demo-a', created_at: new Date(t0).toISOString(), content: DEMO_SETUP(9, 58, 26.5, 26, 4) },
        { id: 's2', owner_id: ami, car: 'ks_porsche_911_gt3_r_2016', track: 'q3_demo', name: 'Ami_v2', notes: 'Répartiteur vers l’arrière, barre AV plus souple', hash: 'demo-b', created_at: new Date(t0 + 20 * 3600e3).toISOString(), content: DEMO_SETUP(8, 56, 27, 26, 3) },
      ],
      events: [
        { id: 'e2', championship_id: champ.id, name: 'GT3 · Circuit Q3', notes: '', created_by: me, track: DEMO_TRACKS.q3, cars: [DEMO_CARS.gt3r], starts_at: new Date(t0 - 3600e3).toISOString(), ends_at: new Date(now + 26 * 3600e3).toISOString(), conditions: cond() },
        { id: 'e4', championship_id: null, name: 'MX-5 Cup · Spa', notes: 'Hors championnat, pour le plaisir.', created_by: ami, track: DEMO_TRACKS.spa, cars: [DEMO_CARS.mx5], starts_at: new Date(now - 5 * 3600e3).toISOString(), ends_at: new Date(now + 3 * 86400e3).toISOString(), conditions: cond({ time: '17:30', weather: '5_light_clouds', ambient: 19, road: 24, grip: { preset: 'green', start: 95, randomness: 2, lap_gain: 132, transfer: 90 }, abs: 'off', tc: 'off' }) },
        { id: 'e1', championship_id: champ.id, name: 'GT3 · Vallelunga', notes: '', created_by: me, track: DEMO_TRACKS.vallelunga, cars: [DEMO_CARS.gt3r], starts_at: new Date(pastStart).toISOString(), ends_at: new Date(pastStart + 48 * 3600e3).toISOString(), conditions: cond({ time: '16:00', ambient: 20, road: 27 }) },
        { id: 'e3', championship_id: champ.id, name: 'Prototypes · Brands Hatch', notes: 'Voiture mod : à installer avant l’ouverture.', created_by: ami, track: DEMO_TRACKS.brands, cars: [DEMO_CARS.lmp], starts_at: new Date(now + 4 * 86400e3).toISOString(), ends_at: new Date(now + 6 * 86400e3).toISOString(), conditions: cond({ time: '12:00', weather: '6_mid_clouds', ambient: 16, road: 21, fuel_rate: 1, tyre_wear: 1 }) },
      ],
      championships: [champ],
      ...demoLines(demo, me),
    };
    return data;
  }

  /** Tours enregistrés sur ce PC (file + archive), ajoutés au pilote de démonstration. */
  async function localLaps() {
    if (!isTauri) return [];
    try {
      const [q, a] = await Promise.all([call('queue_list'), call('archive_list')]);
      return [...q, ...a].map((l) => ({ ...l, driver_id: me }));
    } catch {
      return [];
    }
  }

  return {
    mode: 'demo',
    async currentUser() {
      return { id: me, email: 'demo' };
    },
    onAuth() {
      return () => {};
    },
    async signIn() {
      return { id: me };
    },
    async signUp() {
      return { id: me };
    },
    async signOut() {},
    async loadAll() {
      const d = await load();
      const local = await localLaps();
      const ids = new Set(local.map((l) => l.id));
      return {
        profiles: d.profiles,
        laps: [...local, ...d.laps.filter((l) => !ids.has(l.id))],
        setups: d.setups,
        events: d.events,
        championships: d.championships,
      };
    },
    async telemetry(lap) {
      const d = await load();
      return d.telemetry[lap.id] || (await localTelemetry(lap.id));
    },
    async trackOutline(lap) {
      const d = await load();
      return lap.track === 'q3_demo' ? d.outline : localOutline(lap);
    },
    async uploadLap() {},
    async publishSetup(s) {
      const d = await load();
      const row = { ...s, id: crypto.randomUUID(), owner_id: me, created_at: new Date().toISOString() };
      d.setups = [row, ...d.setups.filter((x) => !(x.owner_id === me && x.hash === s.hash))];
      emit('setups');
      return row;
    },
    async setupContent(s) {
      return s.content;
    },
    async deleteSetup(s) {
      const d = await load();
      d.setups = d.setups.filter((x) => x.id !== s.id);
      emit('setups');
    },
    async saveEvent(ev) {
      const d = await load();
      const row = { ...ev, id: ev.id || crypto.randomUUID(), created_by: ev.created_by || me, created_at: ev.created_at || new Date().toISOString() };
      d.events = [row, ...d.events.filter((x) => x.id !== row.id)];
      emit('events');
      return row;
    },
    async deleteEvent(id) {
      const d = await load();
      d.events = d.events.filter((x) => x.id !== id);
      emit('events');
    },
    async saveChampionship(c) {
      const d = await load();
      const row = { ...c, id: c.id || crypto.randomUUID(), created_at: c.created_at || new Date().toISOString() };
      d.championships = [row, ...d.championships.filter((x) => x.id !== row.id)];
      emit('championships');
      return row;
    },
    async deleteChampionship(id) {
      const d = await load();
      d.championships = d.championships.filter((x) => x.id !== id);
      emit('championships');
    },
    async updatePseudo(p) {
      const d = await load();
      d.profiles = d.profiles.map((x) => (x.id === me ? { ...x, pseudo: p } : x));
      emit('profiles');
    },
    subscribe(cb) {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    async ping() {},
  };
}
