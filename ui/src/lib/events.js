// Événements : conditions, préréglages, conformité des tours, contenu manquant.

import { comboKey } from './format.js';

// Adhérence : préréglages du jeu (départ %, variabilité, tours pour +1 %, report %).
export const GRIP_PRESETS = [
  { id: 'dusty', label: 'Poussiéreuse', start: 86, randomness: 1, lap_gain: 30, transfer: 50 },
  { id: 'old', label: 'Ancienne', start: 89, randomness: 3, lap_gain: 50, transfer: 80 },
  { id: 'slow', label: 'Lente', start: 96, randomness: 1, lap_gain: 300, transfer: 80 },
  { id: 'green', label: 'Verte', start: 95, randomness: 2, lap_gain: 132, transfer: 90 },
  { id: 'fast', label: 'Rapide', start: 98, randomness: 2, lap_gain: 700, transfer: 80 },
  { id: 'optimum', label: 'Optimale', start: 100, randomness: 0, lap_gain: 1, transfer: 100 },
];

export const WEATHER_LABELS = {
  '1_heavy_fog': 'Brouillard épais',
  '2_light_fog': 'Brouillard léger',
  '3_clear': 'Dégagé',
  '4_mid_clear': 'Peu nuageux',
  '5_light_clouds': 'Nuages légers',
  '6_mid_clouds': 'Nuageux',
  '7_heavy_clouds': 'Couvert',
};

export function weatherLabel(id) {
  if (WEATHER_LABELS[id]) return WEATHER_LABELS[id];
  return id.replace(/^(\d+_|sol_\d+_)/, (m) => (m.startsWith('sol') ? 'Sol · ' : '')).replace(/_/g, ' ');
}

export const ASSIST_LABEL = { off: 'Coupé', factory: 'Usine', on: 'Activé' };

/** Conditions par défaut : « Duel », un réglage qui isole le pilotage. */
export function defaultConditions() {
  return {
    session_minutes: 60,
    time: '14:00',
    time_mult: 1,
    weather: '3_clear',
    ambient: 24,
    road: 31,
    wind_min: 0,
    wind_max: 0,
    wind_dir: 0,
    grip: { preset: 'optimum', start: 100, randomness: 0, lap_gain: 1, transfer: 100 },
    abs: 'factory',
    tc: 'factory',
    stability: 0,
    auto_clutch: false,
    auto_shifter: false,
    auto_blip: true,
    ideal_line: false,
    fuel_rate: 0,
    tyre_wear: 0,
    damage: 0,
    tyre_blankets: true,
    penalties: true,
    allowed_tyres_out: 2,
    visual_damage: true,
    slipstream: 1,
  };
}

/** Préréglages applicables d'un clic (ne touchent ni l'heure, ni la météo, ni la piste). */
export const CONDITION_PRESETS = [
  {
    id: 'duel',
    label: 'Duel',
    hint: 'Aides d’usine, sans usure, sans consommation, sans dégâts',
    apply: { abs: 'factory', tc: 'factory', stability: 0, auto_clutch: false, auto_shifter: false, auto_blip: true, ideal_line: false, fuel_rate: 0, tyre_wear: 0, damage: 0, tyre_blankets: true, penalties: true },
  },
  {
    id: 'pro',
    label: 'Pro',
    hint: 'Aides coupées, usure, consommation et dégâts réels',
    apply: { abs: 'off', tc: 'off', stability: 0, auto_clutch: false, auto_shifter: false, auto_blip: false, ideal_line: false, fuel_rate: 1, tyre_wear: 1, damage: 100, tyre_blankets: false, penalties: true },
  },
  {
    id: 'realiste',
    label: 'Réaliste',
    hint: 'Aides d’usine, usure, consommation et dégâts réels',
    apply: { abs: 'factory', tc: 'factory', stability: 0, auto_clutch: false, auto_shifter: false, auto_blip: true, ideal_line: false, fuel_rate: 1, tyre_wear: 1, damage: 100, tyre_blankets: true, penalties: true },
  },
];

export function eventStatus(ev, now = Date.now()) {
  const s = Date.parse(ev.starts_at);
  const e = Date.parse(ev.ends_at);
  if (now < s) return 'a_venir';
  if (now >= e) return 'terminee';
  return 'en_cours';
}

export const STATUS_LABEL = { a_venir: 'À venir', en_cours: 'En cours', terminee: 'Terminé' };

export function trackKey(ev) {
  return `${ev.track.id}|${ev.track.layout || ''}`;
}

export function eventCombos(ev) {
  return ev.cars.map((c) => comboKey({ car: c.id, track: ev.track.id, layout: ev.track.layout || '' }));
}

const near = (a, b, tol) => Math.abs((a ?? 0) - (b ?? 0)) <= tol;
// Le jeu exprime dégâts et stabilité en fraction (0–1) ou en % selon la page : on ramène à 0–1.
const frac = (v) => (v > 1.0001 ? v / 100 : v);
const mult = (v) => (v === 0 ? 'sans' : `×${+(+v).toFixed(2)}`);

/**
 * Conformité d'un tour aux règles de l'événement, d'après les conditions relevées dans le
 * jeu. Principe : les aides peuvent être inférieures à celles autorisées, jamais
 * supérieures ; usure, consommation et dégâts doivent être identiques.
 * Renvoie { ok, checked, reasons }.
 */
export function conformity(lap, ev) {
  const c = ev.conditions || {};
  const lc = lap.conditions;
  const reasons = [];
  if (!lc || Object.keys(lc).length === 0) return { ok: true, checked: false, reasons };

  if (c.fuel_rate != null && !near(lc.fuel_rate, c.fuel_rate, 0.01)) reasons.push(`Consommation ${mult(lc.fuel_rate)} au lieu de ${mult(c.fuel_rate)}`);
  if (c.tyre_wear != null && !near(lc.tyre_wear_rate, c.tyre_wear, 0.01)) reasons.push(`Usure ${mult(lc.tyre_wear_rate)} au lieu de ${mult(c.tyre_wear)}`);
  if (c.damage != null && !near(frac(lc.damage), c.damage / 100, 0.011)) reasons.push(`Dégâts ${Math.round(frac(lc.damage) * 100)} % au lieu de ${c.damage} %`);
  if (c.tyre_blankets === false && lc.tyre_blankets) reasons.push('Couvertures chauffantes non autorisées');
  if (c.stability != null && frac(lc.stability) > c.stability / 100 + 0.011) reasons.push(`Stabilité ${Math.round(frac(lc.stability) * 100)} % (max ${c.stability} %)`);
  if (c.auto_clutch === false && lc.auto_clutch) reasons.push('Embrayage auto non autorisé');
  if (c.auto_blip === false && lc.auto_blip) reasons.push('Talon-pointe auto non autorisé');
  if (c.ideal_line === false && lc.ideal_line) reasons.push('Trajectoire idéale affichée');
  if (c.abs === 'off' && lc.abs_on) reasons.push('ABS actif');
  if (c.tc === 'off' && lc.tc_on) reasons.push('Antipatinage actif');
  if (c.penalties && lc.penalties === false) reasons.push('Pénalités désactivées');
  return { ok: reasons.length === 0, checked: true, reasons };
}

/**
 * Tours d'un événement, annotés de leur conformité : tours lancés par Quick Play pour cet
 * événement, ou roulés sur une voiture autorisée et le bon circuit pendant la fenêtre.
 */
export function lapsOfEvent(laps, ev) {
  const s = Date.parse(ev.starts_at);
  const e = Date.parse(ev.ends_at);
  const carIds = new Set(ev.cars.map((c) => c.id));
  const tk = trackKey(ev);
  return laps
    .filter((l) => {
      if (l.event_id) return l.event_id === ev.id;
      const t = Date.parse(l.recorded_at);
      return carIds.has(l.car) && `${l.track}|${l.layout || ''}` === tk && t >= s && t < e;
    })
    .map((l) => {
      const conf = conformity(l, ev);
      return { ...l, conform: conf.ok, conform_checked: conf.checked, conform_reasons: conf.reasons };
    });
}

/** État du contenu de l'événement sur ce PC (null si inconnu, hors application). */
export function contentStatus(ev, content) {
  if (!content) return null;
  const cars = ev.cars.map((c) => {
    const local = content.cars.find((x) => x.id === c.id);
    return { ...c, installed: !!local, skins: local?.skins ?? [] };
  });
  const local = content.tracks.find((t) => t.id === ev.track.id && (t.layout || '') === (ev.track.layout || ''));
  const track = { ...ev.track, installed: !!local };
  const missing = [...cars.filter((c) => !c.installed), ...(track.installed ? [] : [track])];
  return { cars, track, missing, ready: track.installed && cars.some((c) => c.installed) };
}

/** Conditions en paires libellé / valeur, pour l'en-tête d'un événement. */
export function conditionsChips(c) {
  if (!c) return [];
  const grip = GRIP_PRESETS.find((g) => g.id === c.grip?.preset)?.label ?? `${c.grip?.start ?? 100} %`;
  const mult = (v) => (v === 0 ? null : `×${v}`);
  return [
    { k: 'Heure', v: `${c.time} · ${weatherLabel(c.weather)}` },
    { k: 'Air', v: `${c.ambient} °C` },
    { k: 'Piste', v: `${c.road} °C` },
    { k: 'Grip', v: grip },
    { k: 'Aides', v: `ABS ${ASSIST_LABEL[c.abs].toLowerCase()} · TC ${ASSIST_LABEL[c.tc].toLowerCase()}` },
    { k: 'Usure', v: mult(c.tyre_wear) },
    { k: 'Conso', v: mult(c.fuel_rate) },
    { k: 'Dégâts', v: c.damage === 0 ? null : `${c.damage} %` },
  ];
}

/** Résumé court des conditions, pour les cartes et en-têtes. */
export function conditionsSummary(c) {
  if (!c) return [];
  const grip = GRIP_PRESETS.find((g) => g.id === c.grip?.preset)?.label ?? `${c.grip?.start ?? 100} %`;
  return [
    `${c.time} · ${weatherLabel(c.weather)}`,
    `Air ${c.ambient} °C · piste ${c.road} °C`,
    `Grip ${grip.toLowerCase()}`,
    `ABS ${ASSIST_LABEL[c.abs].toLowerCase()} · TC ${ASSIST_LABEL[c.tc].toLowerCase()}`,
    c.tyre_wear === 0 ? 'Sans usure' : `Usure ×${c.tyre_wear}`,
    c.fuel_rate === 0 ? 'Sans conso' : `Conso ×${c.fuel_rate}`,
    c.damage === 0 ? 'Sans dégâts' : `Dégâts ${c.damage} %`,
  ];
}
