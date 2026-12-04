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

/** Distance atteinte par le tour au temps t (ms depuis la ligne). */
export function distAtTime(tel, t) {
  const T = tel.t;
  const n = T.length;
  if (t <= T[0]) return tel.dist[0];
  if (t >= T[n - 1]) return tel.dist[n - 1];
  let lo = 0;
  let hi = n - 1;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (T[mid] <= t) lo = mid;
    else hi = mid;
  }
  const k = T[hi] > T[lo] ? (t - T[lo]) / (T[hi] - T[lo]) : 0;
  return tel.dist[lo] + (tel.dist[hi] - tel.dist[lo]) * k;
}

/** Bornes des secteurs officiels d'un tour, en distance, à partir de ses temps de secteur. */
export function sectorBounds(tel, sectorsMs) {
  if (!tel || !sectorsMs?.length) return [];
  const L = lapLength(tel);
  let acc = 0;
  return sectorsMs.map((ms, i) => {
    const from = distAtTime(tel, acc);
    acc += ms;
    const to = i === sectorsMs.length - 1 ? L : distAtTime(tel, acc);
    return { i, from, to };
  });
}

const DEFAULT_HALF_WIDTH = 6;

/**
 * Bande de piste échantillonnée le long du tour de référence : pour chaque point du tour,
 * projection sur l'axe du circuit, puis bords gauche et droit à la largeur de la ligne d'IA.
 * Sans plan du circuit, bande de largeur type centrée sur le tour (`estimated`).
 */
export function trackBand(outline, ref, step = 3) {
  const L = lapLength(ref);
  const ds = [];
  for (let d = 0; d < L; d += step) ds.push(d);
  ds.push(L);
  const px = ds.map((d) => valueAt(ref, 'x', d));
  const pz = ds.map((d) => valueAt(ref, 'z', d));

  const usable = outline && outline.x?.length >= 10;
  const cx = usable ? outline.x : px;
  const cz = usable ? outline.z : pz;
  const m = cx.length;
  // Largeurs : valeurs inconnues remplacées par la médiane des valeurs connues.
  const known = usable ? [...outline.left, ...outline.right].filter((v) => v > 0).sort((p, q) => p - q) : [];
  const fallbackW = known.length ? known[known.length >> 1] : DEFAULT_HALF_WIDTH;
  const wl = usable ? outline.left.map((v) => (v > 0 ? v : fallbackW)) : cx.map(() => DEFAULT_HALF_WIDTH);
  const wr = usable ? outline.right.map((v) => (v > 0 ? v : fallbackW)) : cx.map(() => DEFAULT_HALF_WIDTH);
  const closed = Math.hypot(cx[0] - cx[m - 1], cz[0] - cz[m - 1]) < 40;

  // Normales gauches aux sommets (moyenne des deux segments voisins).
  const nx = new Float64Array(m);
  const nz = new Float64Array(m);
  for (let j = 0; j < m; j++) {
    const jp = j > 0 ? j - 1 : closed ? m - 2 : 0;
    const jn = j < m - 1 ? j + 1 : closed ? 1 : m - 1;
    const dx = cx[jn] - cx[jp];
    const dz = cz[jn] - cz[jp];
    const len = Math.hypot(dx, dz) || 1;
    nx[j] = -dz / len;
    nz[j] = dx / len;
  }

  // Projection d'un point sur le segment j → j+1 : paramètre et distance.
  const proj = (x, z, j) => {
    const j1 = j + 1 < m ? j + 1 : closed ? 0 : j;
    const sx = cx[j1] - cx[j];
    const sz = cz[j1] - cz[j];
    const l2 = sx * sx + sz * sz;
    const u = l2 ? Math.max(0, Math.min(1, ((x - cx[j]) * sx + (z - cz[j]) * sz) / l2)) : 0;
    const qx = cx[j] + sx * u;
    const qz = cz[j] + sz * u;
    return { j, j1, u, qx, qz, e: Math.hypot(x - qx, z - qz) };
  };
  const global = (x, z) => {
    let best = null;
    for (let j = 0; j < m - (closed ? 0 : 1); j++) {
      const p = proj(x, z, j);
      if (!best || p.e < best.e) best = p;
    }
    return best;
  };
  const wrap = (j) => (closed ? ((j % m) + m) % m : Math.max(0, Math.min(m - 2, j)));

  const out = { d: ds, lx: [], lz: [], rx: [], rz: [], cx: [], cz: [], off: [], lat: [], wl: [], wr: [], estimated: !usable };
  let prev = null;
  for (let i = 0; i < ds.length; i++) {
    let best = null;
    if (prev) {
      for (let k = -15; k <= 40; k++) {
        const p = proj(px[i], pz[i], wrap(prev.j + k));
        if (!best || p.e < best.e) best = p;
      }
    }
    if (!best || best.e > 30) best = global(px[i], pz[i]);
    prev = best;
    const { j, j1, u, qx, qz } = best;
    let ex = nx[j] + (nx[j1] - nx[j]) * u;
    let ez = nz[j] + (nz[j1] - nz[j]) * u;
    const el = Math.hypot(ex, ez) || 1;
    ex /= el;
    ez /= el;
    out.cx.push(qx);
    out.cz.push(qz);
    out.wl.push(wl[j] + (wl[j1] - wl[j]) * u);
    out.wr.push(wr[j] + (wr[j1] - wr[j]) * u);
    out.off.push({ ex, ez });
    // Écart latéral signé du tour de référence (> 0 : côté de la normale).
    out.lat.push((px[i] - qx) * ex + (pz[i] - qz) * ez);
  }

  // Sens des largeurs : la ligne d'IA donne gauche/droite dans le sens de marche, dont
  // l'orientation à l'écran dépend du repère. On garde celui où le tour reste dans la piste.
  let inside = 0;
  let swapped = 0;
  for (let i = 0; i < ds.length; i++) {
    const s = out.lat[i];
    if (s <= out.wl[i] + 0.5 && -s <= out.wr[i] + 0.5) inside++;
    if (s <= out.wr[i] + 0.5 && -s <= out.wl[i] + 0.5) swapped++;
  }
  const swap = swapped > inside;
  for (let i = 0; i < ds.length; i++) {
    const { ex, ez } = out.off[i];
    const a = swap ? out.wr[i] : out.wl[i];
    const b = swap ? out.wl[i] : out.wr[i];
    out.lx.push(out.cx[i] + ex * a);
    out.lz.push(out.cz[i] + ez * a);
    out.rx.push(out.cx[i] - ex * b);
    out.rz.push(out.cz[i] - ez * b);
  }
  delete out.off;
  return out;
}

/** Index du point de la bande le plus proche de la distance d. */
export function bandIndex(band, d) {
  const n = band.d.length;
  const step = band.d[1] - band.d[0] || 1;
  return Math.max(0, Math.min(n - 1, Math.round(d / step)));
}
