// Règles de classement : une seule implémentation, utilisée en ligne et en démonstration.
//
// Un tour compte s'il est lancé (de ligne à ligne, chronométré par Q3), réel (pas simulé)
// et conforme aux conditions de l'événement. Les limites de piste ne sont pas jugées : c'est
// le fair-play des pilotes qui compte, un tour « coupé » compte donc.
// Départage : meilleur tour, puis deuxième meilleur tour.

import { eventStatus, lapsOfEvent } from './events.js';

/**
 * En dessous, ce n'est pas un tour : les anciennes versions de Q3 (chrono d'AC) prenaient
 * pour un tour le passage de la ligne juste après une téléportation (Active Reset).
 */
export const MIN_LAP_MS = 15000;

export function counts(lap) {
  return lap.kind === 'flying' && lap.source !== 'simulation' && lap.conform !== false && lap.lap_time_ms >= MIN_LAP_MS;
}

/** Pourquoi un tour ne compte pas (null s'il compte). */
export function whyNot(lap) {
  if (lap.source === 'simulation') return 'Tour simulé';
  if (lap.kind === 'out') return 'Sortie des stands';
  if (lap.kind === 'in') return 'Rentrée aux stands';
  if (lap.kind !== 'flying') return 'Tour incomplet';
  if (lap.lap_time_ms < MIN_LAP_MS) return 'Téléportation, pas un tour';
  if (lap.conform === false) return lap.conform_reasons?.length ? lap.conform_reasons.join(' ; ') : 'Non conforme';
  return null;
}

/** Classement d'un ensemble de tours ; une ligne par pilote, triée par position. */
export function standings(laps) {
  const by = new Map();
  for (const l of laps) {
    if (!by.has(l.driver_id)) by.set(l.driver_id, { driver_id: l.driver_id, all: [], ok: [] });
    const d = by.get(l.driver_id);
    d.all.push(l);
    if (counts(l)) d.ok.push(l);
  }
  const rows = [...by.values()].map((d) => {
    d.ok.sort((a, b) => a.lap_time_ms - b.lap_time_ms || Date.parse(a.recorded_at) - Date.parse(b.recorded_at));
    const best = d.ok[0] || null;
    const nSect = Math.max(0, ...d.ok.map((l) => l.sectors_ms?.length || 0));
    // Meilleurs secteurs (tour idéal) parmi les tours retenus.
    const bestSectors = Array.from({ length: nSect }, (_, i) => Math.min(...d.ok.map((l) => l.sectors_ms?.[i] ?? Infinity)));
    const ideal = bestSectors.length && bestSectors.every(isFinite) ? bestSectors.reduce((a, b) => a + b, 0) : null;
    return {
      driver_id: d.driver_id,
      best,
      best_ms: best?.lap_time_ms ?? null,
      second_ms: d.ok[1]?.lap_time_ms ?? null,
      valid_laps: d.ok.length,
      total_laps: d.all.filter((l) => l.kind === 'flying' && l.source !== 'simulation').length,
      best_sectors: bestSectors,
      ideal_ms: ideal,
      last_at: d.all.reduce((m, l) => (l.recorded_at > m ? l.recorded_at : m), ''),
    };
  });
  rows.sort((a, b) => cmp(a.best_ms, b.best_ms) || cmp(a.second_ms, b.second_ms));
  let pos = 0;
  rows.forEach((r, i) => {
    const tied = i > 0 && r.best_ms === rows[i - 1].best_ms && r.second_ms === rows[i - 1].second_ms;
    pos = tied ? pos : i + 1;
    r.position = r.best_ms == null ? null : pos;
  });
  return rows;
}

function cmp(a, b) {
  if (a == null && b == null) return 0;
  if (a == null) return 1;
  if (b == null) return -1;
  return a - b;
}

/** Classement général d'un championnat : points des événements terminés. */
export function championshipTable(champ, events, laps, profiles, now = Date.now()) {
  const evs = events
    .filter((e) => e.championship_id === champ.id)
    .sort((a, b) => Date.parse(a.starts_at) - Date.parse(b.starts_at));
  const table = new Map(profiles.map((p) => [p.id, { driver_id: p.id, points: 0, wins: 0, per: {} }]));
  for (const ev of evs) {
    if (eventStatus(ev, now) !== 'terminee') continue;
    for (const s of standings(lapsOfEvent(laps, ev))) {
      if (s.position == null) continue;
      const pts = champ.points?.[s.position - 1] ?? 0;
      const row = table.get(s.driver_id) || { driver_id: s.driver_id, points: 0, wins: 0, per: {} };
      row.points += pts;
      if (s.position === 1) row.wins += 1;
      row.per[ev.id] = { position: s.position, points: pts };
      table.set(s.driver_id, row);
    }
  }
  const rows = [...table.values()].sort((a, b) => b.points - a.points || b.wins - a.wins);
  return { events: evs, rows };
}

/**
 * Fil d'activité d'un événement : chaque amélioration du meilleur tour d'un pilote, avec
 * le gain obtenu et s'il prend la tête.
 */
export function improvements(laps, ev) {
  const sorted = laps.filter(counts).sort((a, b) => (a.recorded_at < b.recorded_at ? -1 : 1));
  const best = new Map();
  const out = [];
  for (const l of sorted) {
    const prev = best.get(l.driver_id);
    if (prev == null || l.lap_time_ms < prev) {
      best.set(l.driver_id, l.lap_time_ms);
      const others = [...best.entries()].filter(([d]) => d !== l.driver_id).map(([, t]) => t);
      const leader = others.length === 0 || l.lap_time_ms < Math.min(...others);
      out.push({ event: ev, lap: l, gain: prev == null ? null : prev - l.lap_time_ms, leader, first: prev == null });
    }
  }
  return out;
}

/**
 * Regroupe les tours en sessions de roulage (une sortie en piste). Les tours récents
 * portent l'identifiant de session de l'enregistreur ; pour les autres, une nouvelle
 * session commence après 30 min sans tour ou quand la numérotation repart en arrière.
 * Renvoie les sessions, la plus récente d'abord.
 */
export function sessions(laps) {
  const byDriver = new Map();
  for (const l of [...laps].sort((a, b) => (a.recorded_at < b.recorded_at ? -1 : 1))) {
    if (!byDriver.has(l.driver_id)) byDriver.set(l.driver_id, []);
    byDriver.get(l.driver_id).push(l);
  }
  const out = [];
  for (const [driver_id, list] of byDriver) {
    let cur = null;
    let prev = null;
    for (const l of list) {
      const key = l.session_id;
      const gapMin = prev ? (Date.parse(l.recorded_at) - Date.parse(prev.recorded_at)) / 60000 : Infinity;
      const fresh = !cur || (key ? key !== cur.key : prev.session_id || gapMin > 30 || l.lap_number <= prev.lap_number);
      if (fresh) {
        cur = { id: key ?? `${driver_id}-${l.recorded_at}`, key: key ?? null, driver_id, laps: [] };
        out.push(cur);
      }
      cur.laps.push(l);
      prev = l;
    }
  }
  for (const s of out) {
    s.start = s.laps[0].recorded_at;
    s.end = s.laps[s.laps.length - 1].recorded_at;
    s.counted = s.laps.filter(counts).sort((a, b) => a.lap_time_ms - b.lap_time_ms);
  }
  return out.sort((a, b) => (a.end < b.end ? 1 : -1));
}
