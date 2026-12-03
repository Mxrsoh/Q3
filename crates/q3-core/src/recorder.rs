//! Chronométrage de Q3 : machine à états qui découpe le flux de trames en tours avec sa
//! propre horloge et sa propre détection de la ligne, indépendamment du chrono d'AC.
//!
//! Pourquoi : avec un « Active Reset » (téléportation avant la ligne pour relancer un tour),
//! AC ne remet pas son chrono à zéro et compte dans le tour suivant le temps perdu avant
//! la téléportation (+15 s, voire plus). Q3 chronomètre donc lui-même :
//!
//! - **horloge** : temps de jeu cumulé à partir du chrono d'AC (`iCurrentTime`), qui
//!   s'arrête en pause ; ses remises à zéro (fin de tour AC, téléportation) sont recousues ;
//! - **ligne** : passage de la position normalisée de 0,99 à 0,00, instant interpolé
//!   entre les deux trames (précision de l'ordre de la milliseconde) ;
//! - **téléportation** : déplacement impossible entre deux trames vu la vitesse. Le tour en
//!   cours est abandonné ; le suivant commence au prochain passage de la ligne ;
//! - **tour complet** : de ligne à ligne, sans téléportation, en passant par tout le
//!   circuit. Quand AC a chronométré exactement le même tour, son temps officiel est repris.
//!
//! Les limites de piste ne sont pas jugées : c'est le fair-play des pilotes qui compte.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::frame::{Aids, Frame, GameStatus};
use crate::resample::{resample, RawSample, Telemetry};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LapKind {
    /// Tour lancé, complet de ligne à ligne.
    Flying,
    /// Tour de sortie des stands.
    Out,
    /// Tour de rentrée aux stands.
    In,
    /// Tour partiel (anciennes versions de Q3 uniquement).
    Incomplete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LapRecord {
    pub id: Uuid,
    /// Session de roulage (une sortie en piste) : change à chaque retour au stand ou
    /// changement de voiture ou de circuit.
    pub session_id: Uuid,
    pub car: String,
    pub track: String,
    pub layout: String,
    /// Numéro du tour dans la session (1 = premier tour bouclé).
    pub lap_number: i32,
    pub lap_time_ms: i32,
    pub sectors_ms: Vec<i32>,
    /// Toujours vrai pour les tours chronométrés par Q3 (les limites de piste ne sont pas
    /// jugées) ; conservé pour les tours des anciennes versions.
    pub valid: bool,
    pub invalid_reason: Option<String>,
    pub kind: LapKind,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
    pub track_length_m: f32,
    pub air_temp: f32,
    pub road_temp: f32,
    pub grip: f32,
    /// Conditions effectivement appliquées par le jeu pendant le tour.
    pub conditions: LapConditions,
    #[serde(skip)]
    pub telemetry: Option<Telemetry>,
}

/// Relevé des conditions d'un tour, comparé ensuite aux règles de l'événement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LapConditions {
    #[serde(flatten)]
    pub aids: Aids,
    /// ABS actif à un moment du tour.
    pub abs_on: bool,
    /// Antipatinage actif à un moment du tour.
    pub tc_on: bool,
    pub ideal_line: bool,
    pub air_temp: f32,
    pub road_temp: f32,
    /// Adhérence de la piste au départ du tour (1 = optimum).
    pub grip: f32,
    /// Nombre maximal de roues hors piste observé (information, jamais sanctionné).
    pub max_tyres_out: i32,
}

impl LapRecord {
    /// Seuls les tours lancés comptent au classement.
    pub fn counts(&self) -> bool {
        self.valid && self.kind == LapKind::Flying
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecorderConfig {
    /// Pas de rééchantillonnage, en m.
    pub step_m: f32,
}

impl Default for RecorderConfig {
    fn default() -> Self {
        Self { step_m: 2.0 }
    }
}

/// Trames attendues après le passage de la ligne avant de figer un tour : AC publie son
/// temps officiel avec un léger retard.
const FINALIZE_FRAMES: u32 = 30;
/// Écart maximal entre notre temps et celui d'AC pour reprendre le temps officiel.
const OFFICIAL_TOLERANCE_MS: f64 = 50.0;
/// Fenêtre autour de notre passage de ligne dans laquelle AC doit avoir compté un tour.
const OFFICIAL_WINDOW_MS: f64 = 500.0;
/// Au-delà, deux trames consécutives ne se suivent pas (rechargement, replay…).
const MAX_FRAME_GAP_MS: i32 = 500;
/// Marge de déplacement entre deux trames avant de conclure à une téléportation, en m.
const TELEPORT_MARGIN_M: f32 = 15.0;

/// Quarts de tour à parcourir pour qu'un tour soit complet (bits 1, 2, 3 : 25 %, 50 %, 75 %).
const ALL_QUARTERS: u8 = 0b1110;

#[derive(Debug, Clone, Copy)]
struct Prev {
    cur_ms: i32,
    completed: i32,
    pos: f32,
    x: f32,
    z: f32,
    speed_kmh: f32,
    sector_index: i32,
    in_pit_lane: bool,
}

#[derive(Debug)]
struct LapInProgress {
    /// Horloge au passage de la ligne, en ms.
    start: f64,
    samples: Vec<RawSample>,
    /// Temps du tour à la première trame dans la voie des stands.
    first_pit_lane_t: Option<f64>,
    quarters: u8,
    air_temp: f32,
    road_temp: f32,
    grip: f32,
    cond: LapConditions,
}

#[derive(Debug)]
struct Pending {
    lap: LapInProgress,
    /// Notre temps, en ms.
    time_ms: f64,
    /// Horloge au passage de la ligne.
    end: f64,
    frames: u32,
    /// Temps officiel d'AC, s'il a chronométré le même tour.
    official: Option<i32>,
}

type SessionKey = (String, String, String);

#[derive(Debug)]
pub struct LapRecorder {
    cfg: RecorderConfig,
    session_id: Uuid,
    key: Option<SessionKey>,
    track_length_m: f32,
    /// Tours bouclés dans la session.
    laps_done: i32,
    /// Horloge de jeu, en ms.
    clock: f64,
    /// Intervalle habituel entre deux trames, pour recoudre l'horloge.
    typical_dt: f64,
    prev: Option<Prev>,
    current: Option<LapInProgress>,
    pending: Option<Pending>,
    /// Horloge du dernier tour compté par AC.
    ac_lap_at: Option<f64>,
    /// Début de chaque secteur après le premier, en position normalisée, appris du jeu.
    sector_starts: Vec<Option<f32>>,
    teleports: u32,
}

impl LapRecorder {
    pub fn new(cfg: RecorderConfig) -> Self {
        Self {
            cfg,
            session_id: Uuid::new_v4(),
            key: None,
            track_length_m: 0.0,
            laps_done: 0,
            clock: 0.0,
            typical_dt: 1000.0 / 60.0,
            prev: None,
            current: None,
            pending: None,
            ac_lap_at: None,
            sector_starts: Vec::new(),
            teleports: 0,
        }
    }

    pub fn config(&self) -> &RecorderConfig {
        &self.cfg
    }

    /// Temps du tour en cours selon Q3 (None tant que la ligne n'a pas été franchie).
    pub fn current_lap_ms(&self) -> Option<i32> {
        self.current.as_ref().map(|l| (self.clock - l.start).round() as i32)
    }

    /// Téléportations détectées depuis la création de l'enregistreur.
    pub fn teleports(&self) -> u32 {
        self.teleports
    }

    fn start_lap(&self, f: &Frame, start: f64) -> LapInProgress {
        LapInProgress {
            start,
            samples: Vec::with_capacity(8000),
            first_pit_lane_t: None,
            quarters: 0,
            air_temp: f.air_temp,
            road_temp: f.road_temp,
            grip: f.surface_grip,
            cond: LapConditions {
                aids: f.aids,
                abs_on: f.abs > 0.0,
                tc_on: f.tc > 0.0,
                ideal_line: f.ideal_line,
                air_temp: f.air_temp,
                road_temp: f.road_temp,
                grip: f.surface_grip,
                max_tyres_out: 0,
            },
        }
    }

    fn new_session(&mut self) {
        self.session_id = Uuid::new_v4();
        self.laps_done = 0;
        self.current = None;
    }

    /// Avance l'horloge d'après le chrono d'AC. Renvoie None si les deux trames ne se
    /// suivent pas (saut de temps).
    fn tick(&mut self, f: &Frame, p: &Prev) -> Option<f64> {
        let cur = f.current_time_ms;
        let dt = if cur >= p.cur_ms {
            cur - p.cur_ms
        } else if f.completed_laps > p.completed && f.last_time_ms >= p.cur_ms {
            // AC vient de boucler un tour : fin du tour précédent, puis début du nouveau.
            f.last_time_ms - p.cur_ms + cur
        } else {
            // Chrono remis à zéro entre deux trames (téléportation, outil externe) : on
            // compte une trame habituelle.
            (cur as f64).max(self.typical_dt).round() as i32
        };
        if !(0..=MAX_FRAME_GAP_MS).contains(&dt) {
            return None;
        }
        let dt = dt as f64;
        if dt > 0.0 && cur >= p.cur_ms {
            self.typical_dt = (0.95 * self.typical_dt + 0.05 * dt).clamp(1.0, 100.0);
        }
        self.clock += dt;
        Some(dt)
    }

    /// Déplacement impossible entre deux trames vu la vitesse : téléportation.
    fn is_teleport(&self, f: &Frame, p: &Prev, dt_ms: f64) -> bool {
        let dt = (dt_ms / 1000.0) as f32;
        let v = f.speed_kmh.max(p.speed_kmh).max(0.0) / 3.6;
        let reach = 1.5 * v * dt + 60.0 * dt + TELEPORT_MARGIN_M;
        let dist = ((f.x - p.x).powi(2) + (f.z - p.z).powi(2)).sqrt();
        if dist > reach {
            return true;
        }
        // Position sur le tour : utile si le jeu ne publie pas les coordonnées. La voie des
        // stands, hors de la trajectoire, peut faire sauter la position : on l'ignore.
        if self.track_length_m > 100.0 && !f.is_in_pit_lane && !p.in_pit_lane {
            let mut dp = f.normalized_pos - p.pos;
            dp -= dp.round();
            if dp.abs() * self.track_length_m > reach + 100.0 {
                return true;
            }
        }
        false
    }

    /// Consomme une trame. Renvoie un tour lorsqu'il vient d'être figé.
    pub fn feed(&mut self, f: &Frame) -> Option<LapRecord> {
        let mut done = None;

        if f.status != GameStatus::Live {
            // Pause, replay, menu : l'horloge ne tourne pas. Un tour en attente reste en
            // attente (le jeu publie son temps officiel en piste).
            return done;
        }

        // Changement de voiture, de circuit ou de configuration : nouvelle session.
        let key = (f.car.clone(), f.track.clone(), f.layout.clone());
        if self.key.as_ref() != Some(&key) {
            done = self.finalize();
            self.key = Some(key);
            self.track_length_m = f.track_length_m;
            self.sector_starts = vec![None; f.sector_count.clamp(1, 16) as usize - 1];
            self.ac_lap_at = None;
            self.prev = None;
            self.new_session();
        }

        let Some(p) = self.prev else {
            self.prev = Some(self.snapshot(f));
            return done;
        };

        let dt = self.tick(f, &p);
        let teleport = match dt {
            Some(dt) => self.is_teleport(f, &p, dt),
            None => true,
        };
        let dt = dt.unwrap_or(0.0);

        if f.completed_laps > p.completed {
            self.ac_lap_at = Some(self.clock);
        }

        if teleport {
            self.teleports += 1;
            // Le tour en cours est abandonné ; le suivant partira de la ligne.
            self.current = None;
            // Retour au stand, session relancée : nouvelle sortie en piste.
            if f.is_in_pit || f.completed_laps < p.completed {
                self.new_session();
            }
        } else {
            self.learn_sectors(f, &p);
            let fwd = p.pos > 0.75 && f.normalized_pos < 0.25;
            let back = p.pos < 0.25 && f.normalized_pos > 0.75;
            if fwd {
                // Instant du passage, interpolé entre les deux trames.
                let before = 1.0 - p.pos as f64;
                let after = f.normalized_pos as f64;
                let k = if before + after > 0.0 { before / (before + after) } else { 1.0 };
                let t_line = self.clock - dt + k * dt;
                if let Some(lap) = self.current.take() {
                    if lap.quarters & ALL_QUARTERS == ALL_QUARTERS {
                        done = done.or_else(|| self.finalize());
                        self.pending = Some(Pending { time_ms: t_line - lap.start, end: t_line, lap, frames: 0, official: None });
                    }
                }
                self.current = Some(self.start_lap(f, t_line));
            } else if back {
                // Ligne franchie à l'envers : le tour n'a plus de sens.
                self.current = None;
            }
        }

        // Temps officiel d'AC : même tour, compté au même endroit.
        let ac_lap_at = self.ac_lap_at;
        let ready = match self.pending.as_mut() {
            Some(pd) => {
                pd.frames += 1;
                if let Some(at) = ac_lap_at {
                    if (at - pd.end).abs() <= OFFICIAL_WINDOW_MS
                        && f.last_time_ms > 0
                        && (f.last_time_ms as f64 - pd.time_ms).abs() <= OFFICIAL_TOLERANCE_MS
                    {
                        pd.official = Some(f.last_time_ms);
                    }
                }
                pd.frames >= FINALIZE_FRAMES
            }
            None => false,
        };
        if ready {
            done = done.or_else(|| self.finalize());
        }

        if let Some(lap) = self.current.as_mut() {
            let t = self.clock - lap.start;
            lap.cond.abs_on |= f.abs > 0.0;
            lap.cond.tc_on |= f.tc > 0.0;
            lap.cond.ideal_line |= f.ideal_line;
            if !f.is_in_pit_lane {
                lap.cond.max_tyres_out = lap.cond.max_tyres_out.max(f.tyres_out);
            }
            if f.is_in_pit_lane && lap.first_pit_lane_t.is_none() {
                lap.first_pit_lane_t = Some(t);
            }
            let q = (f.normalized_pos.clamp(0.0, 0.999) * 4.0) as u8;
            lap.quarters |= 1 << q;
            lap.samples.push(RawSample {
                t_ms: t as f32,
                pos: f.normalized_pos,
                speed: f.speed_kmh,
                gas: f.gas,
                brake: f.brake,
                steer: f.steer,
                gear: f.gear as f32,
                rpm: f.rpm as f32,
                x: f.x,
                z: f.z,
                acc_lat: f.acc_lat,
                acc_lon: f.acc_lon,
            });
        }

        self.prev = Some(self.snapshot(f));
        done
    }

    fn snapshot(&self, f: &Frame) -> Prev {
        Prev {
            cur_ms: f.current_time_ms,
            completed: f.completed_laps,
            pos: f.normalized_pos,
            x: f.x,
            z: f.z,
            speed_kmh: f.speed_kmh,
            sector_index: f.sector_index,
            in_pit_lane: f.is_in_pit_lane,
        }
    }

    /// Les limites de secteurs ne sont pas publiées par le jeu : on les apprend quand son
    /// index de secteur avance d'un cran.
    fn learn_sectors(&mut self, f: &Frame, p: &Prev) {
        let k = f.sector_index;
        if k >= 1 && k == p.sector_index + 1 && (k as usize) <= self.sector_starts.len() {
            let (a, b) = (p.pos, f.normalized_pos);
            if a <= b && a > 0.01 && b < 0.99 {
                self.sector_starts[k as usize - 1] = Some(0.5 * (a + b));
            }
        }
    }

    /// Temps intermédiaires d'un tour, d'après les limites de secteurs apprises.
    fn sectors(&self, samples: &[RawSample], lap_ms: i32) -> Vec<i32> {
        if self.sector_starts.is_empty() {
            return vec![lap_ms];
        }
        if self.sector_starts.iter().any(|s| s.is_none()) {
            return Vec::new();
        }
        let mut splits = Vec::with_capacity(self.sector_starts.len());
        for b in self.sector_starts.iter().flatten() {
            let hit = samples.windows(2).find(|w| w[0].pos < *b && w[1].pos >= *b && w[1].pos - w[0].pos < 0.5);
            let Some(w) = hit else { return Vec::new() };
            let k = (b - w[0].pos) / (w[1].pos - w[0].pos);
            splits.push((w[0].t_ms + k * (w[1].t_ms - w[0].t_ms)).round() as i32);
        }
        let mut out = Vec::with_capacity(splits.len() + 1);
        let mut last = 0;
        for s in splits {
            if s <= last || s >= lap_ms {
                return Vec::new();
            }
            out.push(s - last);
            last = s;
        }
        out.push(lap_ms - last);
        out
    }

    /// Fige immédiatement le tour en attente (fermeture du jeu, arrêt de l'enregistreur).
    pub fn flush(&mut self) -> Option<LapRecord> {
        self.finalize()
    }

    fn finalize(&mut self) -> Option<LapRecord> {
        let p = self.pending.take()?;
        let (car, track, layout) = self.key.clone().unwrap_or_default();
        let lap = p.lap;
        let lap_time_ms = p.official.unwrap_or(p.time_ms.round() as i32);

        let kind = match lap.first_pit_lane_t {
            Some(t) if t < lap_time_ms as f64 / 2.0 => LapKind::Out,
            Some(_) => LapKind::In,
            None => LapKind::Flying,
        };

        self.laps_done += 1;
        let sectors = self.sectors(&lap.samples, lap_time_ms);
        let telemetry = resample(&lap.samples, self.track_length_m, lap_time_ms as f32, self.cfg.step_m);

        Some(LapRecord {
            id: Uuid::new_v4(),
            session_id: self.session_id,
            car,
            track,
            layout,
            lap_number: self.laps_done,
            lap_time_ms,
            sectors_ms: sectors,
            valid: true,
            invalid_reason: None,
            kind,
            recorded_at: OffsetDateTime::now_utc(),
            track_length_m: self.track_length_m,
            air_temp: lap.air_temp,
            road_temp: lap.road_temp,
            grip: lap.grip,
            conditions: lap.cond,
            telemetry,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Circuit de 1 000 m parcouru à 50 m/s (20 s le tour) sur un cercle, à 60 Hz.
    struct Car {
        s: f64,
        ac_cur: f64,
        ac_completed: i32,
        ac_last: i32,
        /// AC ne compte pas le prochain passage (après une téléportation).
        ac_skip: bool,
        in_pit: bool,
    }

    const L: f64 = 1000.0;
    const V: f64 = 50.0;
    const DT: f64 = 1000.0 / 60.0;

    impl Car {
        fn new(s: f64) -> Self {
            Self { s, ac_cur: 0.0, ac_completed: 0, ac_last: 0, ac_skip: false, in_pit: false }
        }
        fn frame(&self) -> Frame {
            let pos = (self.s / L).rem_euclid(1.0);
            let a = pos * std::f64::consts::TAU;
            let r = L / std::f64::consts::TAU;
            Frame {
                status: GameStatus::Live,
                car: "car".into(),
                track: "track".into(),
                layout: String::new(),
                track_length_m: L as f32,
                sector_count: 3,
                completed_laps: self.ac_completed,
                current_time_ms: self.ac_cur.round() as i32,
                last_time_ms: self.ac_last,
                best_time_ms: 0,
                normalized_pos: pos as f32,
                sector_index: if pos < 1.0 / 3.0 { 0 } else if pos < 2.0 / 3.0 { 1 } else { 2 },
                last_sector_time_ms: 0,
                is_in_pit: self.in_pit,
                is_in_pit_lane: self.in_pit,
                tyres_out: if (0.4..0.41).contains(&pos) { 4 } else { 0 },
                speed_kmh: (V * 3.6) as f32,
                gas: 1.0,
                brake: 0.0,
                steer: 0.0,
                gear: 4,
                rpm: 7000,
                x: (r * a.cos()) as f32,
                y: 0.0,
                z: (r * a.sin()) as f32,
                acc_lat: 0.0,
                acc_lon: 0.0,
                air_temp: 24.0,
                road_temp: 31.0,
                surface_grip: 1.0,
                aids: Aids::default(),
                abs: 0.0,
                tc: 0.0,
                ideal_line: false,
            }
        }
        /// Avance d'une trame, en imitant le chrono d'AC.
        fn step(&mut self) {
            let before = self.s;
            self.s += V * DT / 1000.0;
            self.ac_cur += DT;
            if (before / L).floor() < (self.s / L).floor() {
                if self.ac_skip {
                    self.ac_skip = false;
                } else {
                    // Instant exact du passage, comme le ferait le jeu.
                    let over = (self.s - (self.s / L).floor() * L) / V * 1000.0;
                    self.ac_completed += 1;
                    self.ac_last = (self.ac_cur - over).round() as i32;
                    self.ac_cur = over;
                }
            }
        }
        /// Active Reset : téléportation à `to` m, le chrono d'AC continue.
        fn teleport(&mut self, to: f64) {
            let lap = (self.s / L).floor();
            if to > self.s - lap * L {
                // Retour avant la ligne : AC ne comptera pas ce passage.
                self.s = (lap - 1.0) * L + to;
                self.ac_skip = true;
            } else {
                self.s = lap * L + to;
            }
        }
    }

    fn run(rec: &mut LapRecorder, car: &mut Car, frames: usize, out: &mut Vec<LapRecord>) {
        for _ in 0..frames {
            car.step();
            if let Some(l) = rec.feed(&car.frame()) {
                out.push(l);
            }
        }
    }

    #[test]
    fn plain_laps_use_official_time() {
        let mut rec = LapRecorder::new(RecorderConfig::default());
        let mut car = Car::new(900.0);
        let mut laps = Vec::new();
        run(&mut rec, &mut car, 60 * 70, &mut laps);
        // Départ à 900 m : passage à 2 s, puis 20 s par tour → 3 tours bouclés en 70 s.
        assert_eq!(laps.len(), 3, "{:?}", laps.iter().map(|l| l.lap_time_ms).collect::<Vec<_>>());
        for (i, l) in laps.iter().enumerate() {
            assert_eq!(l.lap_number, i as i32 + 1);
            assert_eq!(l.kind, LapKind::Flying);
            assert!(l.valid, "les roues hors piste ne sont plus sanctionnées");
            assert_eq!(l.conditions.max_tyres_out, 4);
            assert!((l.lap_time_ms - 20_000).abs() <= 2, "{}", l.lap_time_ms);
            assert_eq!(l.sectors_ms.len(), 3, "{:?}", l.sectors_ms);
            assert_eq!(l.sectors_ms.iter().sum::<i32>(), l.lap_time_ms);
            assert!(l.telemetry.is_some());
        }
        assert!(laps.iter().all(|l| l.session_id == laps[0].session_id));
    }

    #[test]
    fn active_reset_restarts_the_lap_at_the_line() {
        let mut rec = LapRecorder::new(RecorderConfig::default());
        let mut car = Car::new(900.0);
        let mut laps = Vec::new();
        // Premier tour lancé complet.
        run(&mut rec, &mut car, 60 * 23, &mut laps);
        assert_eq!(laps.len(), 1);
        // En plein deuxième tour (≈ 1 s après la ligne… puis 8 s de plus), Active Reset à
        // 800 m : 200 m d'élan (4 s) avant la ligne.
        run(&mut rec, &mut car, 60 * 8, &mut laps);
        car.teleport(800.0);
        run(&mut rec, &mut car, 60 * 4 + 60 * 21, &mut laps);
        assert_eq!(laps.len(), 2, "{:?}", laps.iter().map(|l| l.lap_time_ms).collect::<Vec<_>>());
        let l = &laps[1];
        // AC compterait ~33 s (8 + 4 + 20) ; Q3 donne le vrai tour.
        assert!((l.lap_time_ms - 20_000).abs() <= 20, "{}", l.lap_time_ms);
        assert_eq!(l.kind, LapKind::Flying);
        assert_eq!(l.lap_number, 2);
        assert_eq!(l.session_id, laps[0].session_id);
        assert_eq!(rec.teleports(), 1);
        let tel = l.telemetry.as_ref().unwrap();
        assert_eq!(*tel.t.last().unwrap() as i32, l.lap_time_ms);
    }

    #[test]
    fn teleport_forward_never_gives_a_short_lap() {
        let mut rec = LapRecorder::new(RecorderConfig::default());
        let mut car = Car::new(900.0);
        let mut laps = Vec::new();
        run(&mut rec, &mut car, 60 * 5, &mut laps);
        // Téléportation juste avant la ligne au milieu du tour : passage 1 s plus tard.
        car.teleport(950.0);
        run(&mut rec, &mut car, 60 * 2, &mut laps);
        assert!(laps.is_empty(), "aucun tour : {:?}", laps.iter().map(|l| l.lap_time_ms).collect::<Vec<_>>());
        run(&mut rec, &mut car, 60 * 20, &mut laps);
        assert_eq!(laps.len(), 1);
        assert!((laps[0].lap_time_ms - 20_000).abs() <= 20, "{}", laps[0].lap_time_ms);
    }

    #[test]
    fn pause_does_not_count() {
        let mut rec = LapRecorder::new(RecorderConfig::default());
        let mut car = Car::new(900.0);
        let mut laps = Vec::new();
        run(&mut rec, &mut car, 60 * 10, &mut laps);
        let mut paused = car.frame();
        paused.status = GameStatus::Pause;
        for _ in 0..600 {
            assert!(rec.feed(&paused).is_none());
        }
        run(&mut rec, &mut car, 60 * 35, &mut laps);
        assert!(!laps.is_empty());
        assert!((laps[0].lap_time_ms - 20_000).abs() <= 2, "{}", laps[0].lap_time_ms);
    }

    #[test]
    fn back_to_pits_starts_a_new_session() {
        let mut rec = LapRecorder::new(RecorderConfig::default());
        let mut car = Car::new(900.0);
        let mut laps = Vec::new();
        run(&mut rec, &mut car, 60 * 25, &mut laps);
        assert_eq!(laps.len(), 1);
        // Retour au stand (téléportation), le chrono d'AC repart de zéro.
        car.in_pit = true;
        car.s = 500.0;
        car.ac_cur = 0.0;
        car.ac_completed = 0;
        run(&mut rec, &mut car, 1, &mut laps);
        car.in_pit = false;
        car.s = 900.0;
        run(&mut rec, &mut car, 60 * 25, &mut laps);
        assert_eq!(laps.len(), 2);
        assert_ne!(laps[1].session_id, laps[0].session_id);
        assert_eq!(laps[1].lap_number, 1);
    }
}
