//! Plan du circuit : axe et largeur de piste lus dans la ligne d'IA du jeu
//! (`content/tracks/<circuit>/[<configuration>/]ai/fast_lane.ai`).
//!
//! Format du fichier (petit-boutiste) :
//! - en-tête : 4 × i32 (version, nombre de points, temps de référence, échantillons) ;
//! - points : x, y, z, longueur (f32) puis identifiant (i32), 20 octets chacun ;
//! - i32 : nombre de points « étendus » (égal au nombre de points s'ils sont présents) ;
//! - points étendus : 18 × f32 chacun, dont la distance au bord gauche (6e) et au bord
//!   droit (7e).
//!
//! Les coordonnées sont celles du monde du jeu, comme celles de la télémétrie.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// Axe de la piste et largeur de chaque côté, en colonnes.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TrackOutline {
    /// m
    pub x: Vec<f32>,
    /// m
    pub z: Vec<f32>,
    /// Distance de l'axe au bord gauche, en m (0 : inconnue).
    pub left: Vec<f32>,
    /// Distance de l'axe au bord droit, en m (0 : inconnue).
    pub right: Vec<f32>,
}

const HEADER: usize = 16;
const POINT: usize = 20;
const EXTRA: usize = 72;

/// Chemin de la ligne d'IA d'un circuit ; `None` si l'identifiant n'est pas un simple nom.
pub fn ai_spline_path(install_dir: &Path, track: &str, layout: &str) -> Option<PathBuf> {
    let plain = |s: &str| !s.is_empty() && s != "." && s != ".." && !s.contains(['/', '\\', ':']);
    if !plain(track) || !(layout.is_empty() || plain(layout)) {
        return None;
    }
    let mut dir = install_dir.join("content").join("tracks").join(track);
    if !layout.is_empty() {
        dir = dir.join(layout);
    }
    Some(dir.join("ai").join("fast_lane.ai"))
}

/// Plan du circuit installé, `None` s'il est absent ou illisible.
pub fn load(install_dir: &Path, track: &str, layout: &str) -> Option<TrackOutline> {
    let bytes = fs::read(ai_spline_path(install_dir, track, layout)?).ok()?;
    parse_ai_spline(&bytes, 2.0)
}

fn i32_at(b: &[u8], o: usize) -> Option<i32> {
    Some(i32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn f32_at(b: &[u8], o: usize) -> Option<f32> {
    Some(f32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn width(v: f32) -> f32 {
    if v.is_finite() && v > 0.2 && v < 80.0 {
        (v * 10.0).round() / 10.0
    } else {
        0.0
    }
}

/// Lit une ligne d'IA ; garde un point tous les `min_step_m` mètres environ.
pub fn parse_ai_spline(b: &[u8], min_step_m: f32) -> Option<TrackOutline> {
    let n = usize::try_from(i32_at(b, 4)?).ok()?;
    if !(10..=500_000).contains(&n) {
        return None;
    }
    let extra_at = HEADER + n * POINT;
    let has_extra = i32_at(b, extra_at).and_then(|c| usize::try_from(c).ok()) == Some(n)
        && b.len() >= extra_at + 4 + n * EXTRA;
    let mut out = TrackOutline::default();
    let mut last: Option<(f32, f32)> = None;
    for i in 0..n {
        let o = HEADER + i * POINT;
        let x = f32_at(b, o)?;
        let z = f32_at(b, o + 8)?;
        if !x.is_finite() || !z.is_finite() {
            return None;
        }
        if let Some((lx, lz)) = last {
            if i + 1 < n && (x - lx).hypot(z - lz) < min_step_m {
                continue;
            }
        }
        last = Some((x, z));
        let (l, r) = if has_extra {
            let e = extra_at + 4 + i * EXTRA;
            (width(f32_at(b, e + 20)?), width(f32_at(b, e + 24)?))
        } else {
            (0.0, 0.0)
        };
        out.x.push((x * 10.0).round() / 10.0);
        out.z.push((z * 10.0).round() / 10.0);
        out.left.push(l);
        out.right.push(r);
    }
    if out.x.len() < 10 {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ligne d'IA d'un cercle de 100 m de rayon, un point par mètre.
    fn circle(with_extra: bool) -> Vec<u8> {
        let n: usize = 628;
        let mut b = Vec::new();
        for v in [7i32, n as i32, 0, 0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            for v in [100.0 * a.cos(), 3.0, 100.0 * a.sin(), i as f32] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.extend_from_slice(&(i as i32).to_le_bytes());
        }
        if with_extra {
            b.extend_from_slice(&(n as i32).to_le_bytes());
            for _ in 0..n {
                let mut e = [0f32; 18];
                e[5] = 6.0;
                e[6] = 7.5;
                for v in e {
                    b.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
        b
    }

    #[test]
    fn reads_centre_line_and_widths() {
        let o = parse_ai_spline(&circle(true), 2.0).expect("plan");
        assert!(o.x.len() > 250 && o.x.len() < 330, "{} points", o.x.len());
        assert_eq!(o.x.len(), o.left.len());
        assert!((o.x[0] - 100.0).abs() < 0.01 && o.z[0].abs() < 0.01);
        assert!(o.left.iter().all(|&v| v == 6.0));
        assert!(o.right.iter().all(|&v| v == 7.5));
    }

    #[test]
    fn widths_unknown_without_extra_points() {
        let o = parse_ai_spline(&circle(false), 2.0).expect("plan");
        assert!(o.left.iter().chain(&o.right).all(|&v| v == 0.0));
    }

    #[test]
    fn rejects_truncated_or_odd_files() {
        let b = circle(true);
        assert!(parse_ai_spline(&b[..200], 2.0).is_none());
        assert!(parse_ai_spline(&[0u8; 8], 2.0).is_none());
    }

    #[test]
    fn path_stays_inside_tracks_folder() {
        let root = Path::new("C:/ac");
        let p = ai_spline_path(root, "ks_vallelunga", "extended_circuit").unwrap();
        assert!(p.ends_with("content/tracks/ks_vallelunga/extended_circuit/ai/fast_lane.ai"));
        assert!(ai_spline_path(root, "monza", "").unwrap().ends_with("content/tracks/monza/ai/fast_lane.ai"));
        assert!(ai_spline_path(root, "..", "").is_none());
        assert!(ai_spline_path(root, "monza", "../../x").is_none());
        assert!(ai_spline_path(root, "C:", "").is_none());
    }
}
