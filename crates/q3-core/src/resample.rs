//! Rééchantillonnage d'un tour par distance : deux tours se comparent alors point à point,
//! quelle que soit la fréquence d'acquisition.

use serde::{Deserialize, Serialize};

/// Échantillon brut, horodaté par le temps du tour.
#[derive(Debug, Clone, Copy)]
pub struct RawSample {
    pub t_ms: f32,
    pub pos: f32,
    pub speed: f32,
    pub gas: f32,
    pub brake: f32,
    pub steer: f32,
    pub gear: f32,
    pub rpm: f32,
    pub x: f32,
    pub z: f32,
    pub acc_lat: f32,
    pub acc_lon: f32,
}

/// Télémétrie d'un tour, en colonnes, sur une grille de distance régulière.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Telemetry {
    /// Pas de la grille, en m.
    pub step_m: f32,
    pub track_length_m: f32,
    /// Distance depuis la ligne, en m.
    pub dist: Vec<f32>,
    /// Temps écoulé depuis la ligne, en ms.
    pub t: Vec<f32>,
    /// km/h
    pub speed: Vec<f32>,
    /// %
    pub gas: Vec<f32>,
    /// %
    pub brake: Vec<f32>,
    /// %, gauche négatif
    pub steer: Vec<f32>,
    pub gear: Vec<i8>,
    /// tr/min
    pub rpm: Vec<f32>,
    /// m
    pub x: Vec<f32>,
    /// m
    pub z: Vec<f32>,
    /// g
    pub acc_lat: Vec<f32>,
    /// g
    pub acc_lon: Vec<f32>,
}

fn round(v: f32, decimals: i32) -> f32 {
    let k = 10f32.powi(decimals);
    (v * k).round() / k
}

/// Construit la télémétrie rééchantillonnée d'un tour complet.
///
/// - `samples` : échantillons dans l'ordre d'acquisition ;
/// - `lap_time_ms` : temps officiel du tour, qui fixe l'ancrage en fin de grille.
///
/// Les positions proches de la ligne sont « dépliées » : juste après le passage, AC peut
/// encore renvoyer 0,99 ; juste avant, il peut déjà renvoyer 0,00. On ne garde ensuite
/// que des distances strictement croissantes.
pub fn resample(samples: &[RawSample], track_length_m: f32, lap_time_ms: f32, step_m: f32) -> Option<Telemetry> {
    if samples.len() < 10 || track_length_m <= 10.0 || step_m <= 0.0 {
        return None;
    }
    let mut pts: Vec<(f32, RawSample)> = Vec::with_capacity(samples.len());
    let mut last = f32::NEG_INFINITY;
    for s in samples {
        let mut p = s.pos;
        let early = s.t_ms < 0.25 * lap_time_ms;
        let late = s.t_ms > 0.75 * lap_time_ms;
        if early && p > 0.5 {
            p -= 1.0;
        } else if late && p < 0.5 {
            p += 1.0;
        }
        let d = p * track_length_m;
        if d > last {
            pts.push((d, *s));
            last = d;
        }
    }
    if pts.len() < 10 {
        return None;
    }

    // Grille régulière, plus un dernier point exactement sur la ligne d'arrivée.
    let mut grid: Vec<f32> = (0..).map(|i| i as f32 * step_m).take_while(|&d| d < track_length_m - 0.01).collect();
    grid.push(track_length_m);
    let n = grid.len();
    let mut out = Telemetry {
        step_m,
        track_length_m: round(track_length_m, 1),
        dist: Vec::with_capacity(n),
        t: Vec::with_capacity(n),
        speed: Vec::with_capacity(n),
        gas: Vec::with_capacity(n),
        brake: Vec::with_capacity(n),
        steer: Vec::with_capacity(n),
        gear: Vec::with_capacity(n),
        rpm: Vec::with_capacity(n),
        x: Vec::with_capacity(n),
        z: Vec::with_capacity(n),
        acc_lat: Vec::with_capacity(n),
        acc_lon: Vec::with_capacity(n),
    };

    let mut j = 0usize;
    for &d in &grid {
        while j + 1 < pts.len() && pts[j + 1].0 < d {
            j += 1;
        }
        let (a, b) = if j + 1 < pts.len() { (pts[j], pts[j + 1]) } else { (pts[j - 1], pts[j]) };
        let span = b.0 - a.0;
        let k = if span > 0.0 { ((d - a.0) / span).clamp(0.0, 1.0) } else { 0.0 };
        let lerp = |u: f32, v: f32| u + (v - u) * k;
        let (sa, sb) = (a.1, b.1);

        // Le temps est ancré : 0 sur la ligne, temps officiel à l'arrivée.
        let t = if d <= 0.0 {
            0.0
        } else if d <= pts[0].0 {
            sa.t_ms * (d / pts[0].0.max(1e-3)).clamp(0.0, 1.0)
        } else if d >= pts[pts.len() - 1].0 {
            let (dl, tl) = (pts[pts.len() - 1].0, pts[pts.len() - 1].1.t_ms);
            let rem = (track_length_m - dl).max(1e-3);
            tl + (lap_time_ms - tl) * ((d - dl) / rem).clamp(0.0, 1.0)
        } else {
            lerp(sa.t_ms, sb.t_ms)
        };

        out.dist.push(round(d, 1));
        out.t.push(round(t, 0));
        out.speed.push(round(lerp(sa.speed, sb.speed), 1));
        out.gas.push(round(100.0 * lerp(sa.gas, sb.gas), 0));
        out.brake.push(round(100.0 * lerp(sa.brake, sb.brake), 0));
        out.steer.push(round(100.0 * lerp(sa.steer, sb.steer), 1));
        out.gear.push(if k < 0.5 { sa.gear } else { sb.gear } as i8);
        out.rpm.push(round(lerp(sa.rpm, sb.rpm), -1));
        out.x.push(round(lerp(sa.x, sb.x), 1));
        out.z.push(round(lerp(sa.z, sb.z), 1));
        out.acc_lat.push(round(lerp(sa.acc_lat, sb.acc_lat), 2));
        out.acc_lon.push(round(lerp(sa.acc_lon, sb.acc_lon), 2));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(t: f32, pos: f32, speed: f32) -> RawSample {
        RawSample { t_ms: t, pos, speed, gas: 1.0, brake: 0.0, steer: 0.0, gear: 3.0, rpm: 6000.0, x: 0.0, z: 0.0, acc_lat: 0.0, acc_lon: 0.0 }
    }

    #[test]
    fn constant_speed_lap() {
        // 1000 m à 100 m/s : 10 s, échantillonné à 60 Hz.
        let mut s = Vec::new();
        let mut t = 0.0;
        while t <= 10_000.0 {
            s.push(sample(t, (t / 10_000.0) % 1.0, 360.0));
            t += 1000.0 / 60.0;
        }
        // Artefact AC : la première lecture renvoie encore la fin du tour précédent.
        s[0].pos = 0.999;
        let tel = resample(&s, 1000.0, 10_000.0, 2.0).unwrap();
        assert_eq!(tel.dist.len(), 501);
        assert_eq!(*tel.dist.last().unwrap(), 1000.0);
        assert_eq!(tel.t[0], 0.0);
        assert!((tel.t[250] - 5000.0).abs() < 20.0, "t(500 m) = {}", tel.t[250]);
        assert_eq!(*tel.t.last().unwrap(), 10_000.0);
        assert!(tel.t.windows(2).all(|w| w[1] >= w[0]));
    }
}
