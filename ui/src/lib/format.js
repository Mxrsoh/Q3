// Mise en forme des valeurs affichées.

/** 84387 → « 1:24.387 » */
export function lapTime(ms) {
  if (ms == null || !isFinite(ms)) return '—';
  const neg = ms < 0;
  const a = Math.abs(Math.round(ms));
  const m = Math.floor(a / 60000);
  const s = Math.floor((a % 60000) / 1000);
  const r = a % 1000;
  const body = m > 0 ? `${m}:${String(s).padStart(2, '0')}.${String(r).padStart(3, '0')}` : `${s}.${String(r).padStart(3, '0')}`;
  return (neg ? '−' : '') + body;
}

/** Écart signé en secondes : « +0.213 », « −0.087 » */
export function gap(ms, digits = 3) {
  if (ms == null || !isFinite(ms)) return '—';
  if (Math.abs(ms) < 0.5) return '0.000';
  const s = (Math.abs(ms) / 1000).toFixed(digits);
  return (ms > 0 ? '+' : '−') + s;
}

/** Temps de secteur « 28.700 » */
export function sector(ms) {
  if (ms == null) return '—';
  return (ms / 1000).toFixed(3);
}

const STRIP = /^(ks_|rss_|vrc_|tatuusfa1|urd_)/;

/** Identifiant AC → libellé lisible : « ks_porsche_911_gt3_r_2016 » → « Porsche 911 GT3 R 2016 » */
export function prettyId(id) {
  if (!id) return '—';
  return id
    .replace(STRIP, '')
    .split(/[_\s]+/)
    .filter(Boolean)
    .map((w) => (/^(gt\d?|gt3|gt4|lms|rs|r|ii|iii|amg|gte|lmp\d?|f\d|v\d+|dtm|drs|gp|bmw|amg|ss|rt)$/i.test(w) ? w.toUpperCase() : w.charAt(0).toUpperCase() + w.slice(1)))
    .join(' ');
}

export function combo(car, track, layout) {
  return `${prettyId(car)} · ${prettyId(track)}${layout ? ' ' + prettyId(layout) : ''}`;
}

export function comboKey(o) {
  return `${o.car}|${o.track}|${o.layout || ''}`;
}

const dtf = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
const df = new Intl.DateTimeFormat('fr-FR', { weekday: 'short', day: 'numeric', month: 'short' });

export function dateTime(iso) {
  if (!iso) return '—';
  return dtf.format(new Date(iso));
}

const dmf = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short' });

/** « 22 nov. » */
export function dayMonth(iso) {
  if (!iso) return '—';
  return dmf.format(new Date(iso));
}

export function dateOnly(iso) {
  if (!iso) return '—';
  return df.format(new Date(iso));
}

/** Durée restante lisible : « 1 j 4 h », « 3 h 12 min », « 8 min » */
export function remaining(ms) {
  if (ms <= 0) return 'terminée';
  const min = Math.floor(ms / 60000);
  const d = Math.floor(min / 1440);
  const h = Math.floor((min % 1440) / 60);
  const m = min % 60;
  if (d > 0) return `${d} j ${h} h`;
  if (h > 0) return `${h} h ${String(m).padStart(2, '0')} min`;
  return `${m} min`;
}

export function kindLabel(k) {
  return { flying: 'Lancé', out: 'Sortie stands', in: 'Rentrée stands', incomplete: 'Incomplet' }[k] || k;
}

/** « Marceau Williams » → « MW », « Lucas » → « LU » */
export function initials(name) {
  const w = String(name || '?').trim().split(/[\s_-]+/).filter(Boolean);
  return (w.length > 1 ? w[0][0] + w[1][0] : (w[0] || '?').slice(0, 2)).toUpperCase();
}

/** Longueur annoncée par un circuit (« 4085 », « 4085m », « 4.1 km ») → « 4,09 km ». */
export function trackLength(v) {
  if (!v) return '';
  const n = parseFloat(String(v).replace(',', '.').replace(/[^\d.]/g, ''));
  if (!isFinite(n) || n <= 0) return '';
  const km = /km/i.test(String(v)) || n < 50 ? n : n / 1000;
  return `${km.toFixed(2).replace('.', ',')} km`;
}
