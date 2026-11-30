// Analyses de télémétrie. Les tours sont rééchantillonnés par distance (pas régulier) :
// toutes les comparaisons se font à distance égale depuis la ligne.

/** Valeur d'un canal à la distance d (interpolation linéaire). */
export function valueAt(tel, key, d) {
  const arr = tel[key];
  const n = arr.length;
  if (d <= 0) return arr[0];
  const L = tel.dist[n - 1];
  if (d >= L) return arr[n - 1];
  let i = Math.min(n - 2, Math.floor(d / tel.step_m));
  // Le dernier intervalle peut être plus court que le pas.
  while (i < n - 2 && tel.dist[i + 1] < d) i++;
  while (i > 0 && tel.dist[i] > d) i--;
  const d0 = tel.dist[i];
  const d1 = tel.dist[i + 1];
  const k = d1 > d0 ? (d - d0) / (d1 - d0) : 0;
  return arr[i] + (arr[i + 1] - arr[i]) * k;
}

export function lapLength(tel) {
  return tel.dist[tel.dist.length - 1];
}

/** Écart cumulé A − B en ms sur la grille de A (> 0 : A en retard sur B). */
export function deltaSeries(a, b) {
  return a.dist.map((d, i) => a.t[i] - valueAt(b, 't', d));
}

/** Découpage en n mini-secteurs de même longueur ; temps de chacun pour A et B. */
export function miniSectors(a, b, n = 25) {
  const L = Math.min(lapLength(a), lapLength(b));
  const out = [];
  for (let i = 0; i < n; i++) {
    const d0 = (L * i) / n;
    const d1 = (L * (i + 1)) / n;
    const ta = valueAt(a, 't', d1) - valueAt(a, 't', d0);
    const tb = valueAt(b, 't', d1) - valueAt(b, 't', d0);
    out.push({ i, d0, d1, ta, tb, diff: ta - tb });
  }
  return out;
}

/**
 * Zones de freinage de A, appariées avec B : point de freinage, vitesse minimale et temps
 * gagné ou perdu entre le début du freinage et la réaccélération franche.
 */
export function brakingZones(a, b, threshold = 15) {
  const zones = [];
  const n = a.dist.length;
  let i = 0;
  while (i < n) {
    if (a.brake[i] >= threshold) {
      const start = i;
      while (i < n && a.brake[i] >= threshold * 0.5) i++;
      // Longueur minimale : on ignore les effleurements.
      if (a.dist[Math.min(i, n - 1)] - a.dist[start] < 15) continue;
      // Fin de zone : retour plein gaz (> 90 %) après le point de corde.
      let j = i;
      while (j < n - 1 && a.gas[j] < 90 && a.dist[j] - a.dist[start] < 600) j++;
      zones.push({ s: start, e: j });
    } else i++;
  }
  return zones.map((z, k) => {
    const dStart = a.dist[z.s];
    const dEnd = a.dist[z.e];
    // Point de freinage de B : début de freinage (passage du seuil) le plus proche, à ±60 m.
    let bStart = null;
    for (let d = Math.max(2, dStart - 60); d <= dStart + 60; d += 2) {
      const onset = valueAt(b, 'brake', d) >= threshold && valueAt(b, 'brake', d - 2) < threshold;
      if (onset && (bStart == null || Math.abs(d - dStart) < Math.abs(bStart - dStart))) bStart = d;
    }
    let vminA = Infinity;
    let vminB = Infinity;
    let dMinA = dStart;
    for (let d = dStart; d <= dEnd; d += 2) {
      const va = valueAt(a, 'speed', d);
      const vb = valueAt(b, 'speed', d);
      if (va < vminA) {
        vminA = va;
        dMinA = d;
      }
      if (vb < vminB) vminB = vb;
    }
    const from = Math.max(0, dStart - 50);
    const ta = valueAt(a, 't', dEnd) - valueAt(a, 't', from);
    const tb = valueAt(b, 't', dEnd) - valueAt(b, 't', from);
    return {
      n: k + 1,
      from,
      to: dEnd,
      brakeA: dStart,
      brakeB: bStart,
      apex: dMinA,
      vminA,
      vminB,
      diff: ta - tb,
    };
  });
}

/** Indices visibles d'un canal entre d0 et d1, réduits à ~2 points par pixel. */
export function visibleIndices(tel, d0, d1, maxPoints) {
  const n = tel.dist.length;
  const i0 = Math.max(0, Math.floor(d0 / tel.step_m) - 1);
  const i1 = Math.min(n - 1, Math.ceil(d1 / tel.step_m) + 1);
  const stride = Math.max(1, Math.floor((i1 - i0) / maxPoints));
  const idx = [];
  for (let i = i0; i <= i1; i += stride) idx.push(i);
  if (idx[idx.length - 1] !== i1) idx.push(i1);
  return idx;
}

/** Graduations « rondes » couvrant [lo, hi]. */
export function ticks(lo, hi, count = 5) {
  const span = hi - lo;
  if (!(span > 0)) return [lo];
  const raw = span / count;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => span / s <= count) ?? 10 * mag;
  const out = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + 1e-9; v += step) out.push(+v.toFixed(6));
  return out;
}
