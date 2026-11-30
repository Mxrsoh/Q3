// Lecture et comparaison des fichiers de setup d'Assetto Corsa (format INI).

export function parseIni(text) {
  const out = new Map();
  let section = '';
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith(';') || line.startsWith('#')) continue;
    const s = line.match(/^\[(.+)\]$/);
    if (s) {
      section = s[1].trim();
      continue;
    }
    const kv = line.match(/^([^=]+)=(.*)$/);
    if (!kv) continue;
    const key = kv[1].trim();
    // La plupart des paramètres sont « [NOM] VALUE=… » : on les nomme par leur section.
    const name = key === 'VALUE' ? section : `${section}.${key}`;
    out.set(name, kv[2].trim());
  }
  return out;
}

const WHEEL = { LF: 'AVG', RF: 'AVD', LR: 'ARG', RR: 'ARD' };
const NAMES = [
  [/^PRESSURE_(LF|RF|LR|RR)$/, 'Pression pneu'],
  [/^CAMBER_(LF|RF|LR|RR)$/, 'Carrossage'],
  [/^TOE_OUT_(LF|RF|LR|RR)$/, 'Pincement'],
  [/^SPRING_RATE_(LF|RF|LR|RR)$/, 'Raideur ressort'],
  [/^ROD_LENGTH_(LF|RF|LR|RR)$/, 'Hauteur (biellette)'],
  [/^DAMP_BUMP_(LF|RF|LR|RR)$/, 'Amortisseur compression lente'],
  [/^DAMP_FAST_BUMP_(LF|RF|LR|RR)$/, 'Amortisseur compression rapide'],
  [/^DAMP_REBOUND_(LF|RF|LR|RR)$/, 'Amortisseur détente lente'],
  [/^DAMP_FAST_REBOUND_(LF|RF|LR|RR)$/, 'Amortisseur détente rapide'],
  [/^PACKER_RANGE_(LF|RF|LR|RR)$/, 'Butée'],
  [/^WING_(\d)$/, 'Aileron'],
  [/^ARB_FRONT$/, 'Barre anti-roulis AV'],
  [/^ARB_REAR$/, 'Barre anti-roulis AR'],
  [/^FRONT_BIAS$/, 'Répartiteur de freinage AV'],
  [/^BRAKE_POWER_MULT$/, 'Puissance de freinage'],
  [/^FUEL$/, 'Carburant'],
  [/^TYRES$/, 'Gomme'],
  [/^DIFF_POWER$/, 'Différentiel en traction'],
  [/^DIFF_COAST$/, 'Différentiel en lâcher'],
  [/^DIFF_PRELOAD$/, 'Précharge différentiel'],
  [/^FINAL_RATIO$/, 'Rapport de pont'],
  [/^INTERNAL_GEAR_(\d)$/, 'Rapport de boîte'],
  [/^ENGINE_LIMITER$/, 'Limiteur moteur'],
  [/^TRACTION_CONTROL$/, 'Antipatinage'],
  [/^ABS$/, 'ABS'],
];

export function paramLabel(name) {
  for (const [re, label] of NAMES) {
    const m = name.match(re);
    if (m) return m[1] ? `${label} ${WHEEL[m[1]] ?? m[1]}` : label;
  }
  return name;
}

/** Lignes de comparaison, dans l'ordre du premier fichier. */
export function diffSetups(textA, textB) {
  const a = parseIni(textA);
  const b = parseIni(textB);
  const keys = [...new Set([...a.keys(), ...b.keys()])].filter((k) => !k.startsWith('CAR.') && !k.startsWith('__'));
  return keys.map((k) => {
    const va = a.get(k);
    const vb = b.get(k);
    const na = parseFloat(va);
    const nb = parseFloat(vb);
    return {
      key: k,
      label: paramLabel(k),
      a: va ?? '—',
      b: vb ?? '—',
      same: va === vb,
      delta: isFinite(na) && isFinite(nb) && va !== vb ? nb - na : null,
    };
  });
}
