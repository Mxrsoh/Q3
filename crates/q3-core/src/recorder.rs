//! Machine à états qui découpe le flux de trames en tours, juge leur validité et
//! produit la télémétrie rééchantillonnée.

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
    /// Enregistrement commencé en cours de tour, ou session relancée.
    Incomplete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LapRecord {
    pub id: Uuid,
    /// Session de roulage (une sortie en piste) : change à chaque nouvelle session du jeu.
    pub session_id: Uuid,
    pub car: String,
    pub track: String,
    pub layout: String,
    pub lap_number: i32,
    pub lap_time_ms: i32,
    pub sectors_ms: Vec<i32>,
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
    /// Nombre maximal de roues hors piste observé.
    pub max_tyres_out: i32,
}

impl LapRecord {
    /// Seuls les tours lancés et valides comptent au classement.
    pub fn counts(&self) -> bool {
        self.valid && self.kind == LapKind::Flying
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecorderConfig {
    /// Nombre de roues hors piste toléré (règle AC : au-delà de 2, le tour est coupé).
    pub allowed_tyres_out: i32,
    /// Pas de rééchantillonnage, en m.
    pub step_m: f32,
}

impl Default for RecorderConfig {
    fn default() -> Self {
        Self { allowed_tyres_out: 2, step_m: 2.0 }
    }
}

/// Nombre de trames attendues après le passage de la ligne avant de figer un tour :
/// AC met à jour `iLastTime` et `iBestTime` avec un léger retard.
const FINALIZE_FRAMES: u32 = 30;
/// Nombre de trames consécutives hors piste pour déclarer une coupe (filtre anti-bruit).
const CUT_FRAMES: u32 = 2;

#[derive(Debug)]
struct LapInProgress {
    lap_number: i32,
    from_start: bool,
    samples: Vec<RawSample>,
    sectors: Vec<i32>,
    last_sector_index: i32,
    last_game_sector_ms: i32,
    first_pit_lane_t: Option<i32>,
    out_streak: u32,
    cut: bool,
    best_at_start: i32,
    last_current_ms: i32,
    air_temp: f32,
    road_temp: f32,
    grip: f32,
    cond: LapConditions,
}

#[derive(Debug)]
struct Pending {
    lap: LapInProgress,
    estimated_ms: i32,
    frames: u32,
    last_time_ms: i32,
    best_time_ms: i32,
}

type SessionKey = (String, String, String);

#[derive(Debug)]
pub struct LapRecorder {
    cfg: RecorderConfig,
    session_id: Uuid,
    key: Option<SessionKey>,
    track_length_m: f32,
    last_completed: i32,
    current: Option<LapInProgress>,
    pending: Option<Pending>,
}

impl LapRecorder {
    pub fn new(cfg: RecorderConfig) -> Self {
        Self { cfg, session_id: Uuid::new_v4(), key: None, track_length_m: 0.0, last_completed: -1, current: None, pending: None }
    }

    pub fn config(&self) -> &RecorderConfig {
        &self.cfg
    }

    /// Avancement du tour en cours, pour l'affichage d'état.
    pub fn current_lap_ms(&self) -> Option<i32> {
        self.current.as_ref().map(|l| l.last_current_ms)
    }

    fn start_lap(&self, f: &Frame, from_start: bool) -> LapInProgress {
        LapInProgress {
            lap_number: f.completed_laps + 1,
            from_start,
            samples: Vec::with_capacity(8000),
            sectors: Vec::new(),
            last_sector_index: f.sector_index,
            last_game_sector_ms: f.last_sector_time_ms,
            first_pit_lane_t: None,
            out_streak: 0,
            cut: false,
            best_at_start: f.best_time_ms,
            last_current_ms: f.current_time_ms,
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

    /// Consomme une trame. Renvoie un tour lorsqu'il vient d'être figé.
    pub fn feed(&mut self, f: &Frame) -> Option<LapRecord> {
        let mut done = None;

        // Tour en attente de figeage : on lit les temps officiels quelques trames.
        if let Some(p) = self.pending.as_mut() {
            p.frames += 1;
            if f.status == GameStatus::Live {
                p.last_time_ms = f.last_time_ms;
                p.best_time_ms = f.best_time_ms;
            }
            if p.frames >= FINALIZE_FRAMES {
                done = self.finalize();
            }
        }

        if f.status != GameStatus::Live {
            return done;
        }

        // Changement de voiture, de circuit ou de configuration : nouvelle session.
        let key = (f.car.clone(), f.track.clone(), f.layout.clone());
        if self.key.as_ref() != Some(&key) {
            if self.pending.is_some() {
                done = done.or_else(|| self.finalize());
            }
            self.session_id = Uuid::new_v4();
            self.key = Some(key);
            self.track_length_m = f.track_length_m;
            self.last_completed = f.completed_laps;
            self.current = Some(self.start_lap(f, false));
            return done;
        }

        // Passage de la ligne.
        if f.completed_laps == self.last_completed + 1 {
            if let Some(lap) = self.current.take() {
                if self.pending.is_some() {
                    done = done.or_else(|| self.finalize());
                }
                let estimated = lap.last_current_ms;
                self.pending = Some(Pending {
                    lap,
                    estimated_ms: estimated,
                    frames: 0,
                    last_time_ms: f.last_time_ms,
                    best_time_ms: f.best_time_ms,
                });
            }
            self.last_completed = f.completed_laps;
            self.current = Some(self.start_lap(f, true));
        } else if f.completed_laps != self.last_completed {
            // Saut incohérent (session relancée, retour au garage…).
            if f.completed_laps < self.last_completed {
                self.session_id = Uuid::new_v4();
            }
            self.last_completed = f.completed_laps;
            self.current = Some(self.start_lap(f, f.current_time_ms < 1500));
        } else if let Some(lap) = self.current.as_ref() {
            // Chrono revenu en arrière sans passage de ligne : session relancée.
            if f.current_time_ms + 1000 < lap.last_current_ms {
                self.session_id = Uuid::new_v4();
                self.current = Some(self.start_lap(f, f.current_time_ms < 1500));
            }
        }

        if let Some(lap) = self.current.as_mut() {
            lap.last_current_ms = f.current_time_ms;
            lap.cond.abs_on |= f.abs > 0.0;
            lap.cond.tc_on |= f.tc > 0.0;
            lap.cond.ideal_line |= f.ideal_line;
            if !f.is_in_pit_lane {
                lap.cond.max_tyres_out = lap.cond.max_tyres_out.max(f.tyres_out);
            }
            if f.is_in_pit_lane && lap.first_pit_lane_t.is_none() {
                lap.first_pit_lane_t = Some(f.current_time_ms);
            }
            if f.tyres_out > self.cfg.allowed_tyres_out && !f.is_in_pit_lane && f.speed_kmh > 5.0 {
                lap.out_streak += 1;
                if lap.out_streak >= CUT_FRAMES {
                    lap.cut = true;
                }
            } else {
                lap.out_streak = 0;
            }
            // Secteurs : temps mesuré au changement d'index, corrigé par la valeur du jeu.
            if f.sector_index != lap.last_sector_index {
                if f.sector_index == lap.last_sector_index + 1 {
                    let sum: i32 = lap.sectors.iter().sum();
                    lap.sectors.push(f.current_time_ms - sum);
                }
                lap.last_sector_index = f.sector_index;
            }
            if f.last_sector_time_ms != lap.last_game_sector_ms {
                lap.last_game_sector_ms = f.last_sector_time_ms;
                if f.current_time_ms > 1000 && f.last_sector_time_ms > 0 {
                    if let Some(s) = lap.sectors.last_mut() {
                        *s = f.last_sector_time_ms;
                    }
                }
            }
            lap.samples.push(RawSample {
                t_ms: f.current_time_ms as f32,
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
        done
    }

    /// Fige immédiatement le tour en attente (fermeture du jeu, arrêt de l'enregistreur).
    pub fn flush(&mut self) -> Option<LapRecord> {
        self.finalize()
    }

    fn finalize(&mut self) -> Option<LapRecord> {
        let p = self.pending.take()?;
        let (car, track, layout) = self.key.clone().unwrap_or_default();
        let lap = p.lap;

        // Temps officiel si cohérent avec notre estimation, sinon l'estimation.
        let lap_time_ms = if p.last_time_ms > 0 && (p.last_time_ms - p.estimated_ms).abs() < 1000 {
            p.last_time_ms
        } else {
            p.estimated_ms
        };

        let kind = if !lap.from_start {
            LapKind::Incomplete
        } else if let Some(t) = lap.first_pit_lane_t {
            if t < lap_time_ms / 2 { LapKind::Out } else { LapKind::In }
        } else {
            LapKind::Flying
        };

        let mut invalid_reason = None;
        if lap.cut {
            invalid_reason = Some("Coupe de piste".to_string());
        } else if (lap.best_at_start <= 0 || lap_time_ms < lap.best_at_start)
            && p.best_time_ms != lap_time_ms
            && kind == LapKind::Flying
        {
            // Plus rapide que le meilleur tour, mais non retenu par le jeu : AC l'a invalidé.
            invalid_reason = Some("Tour invalidé par AC".to_string());
        }

        let mut sectors = lap.sectors.clone();
        let sum: i32 = sectors.iter().sum();
        if lap_time_ms > sum {
            sectors.push(lap_time_ms - sum);
        }

        let telemetry = if kind == LapKind::Flying {
            resample(&lap.samples, self.track_length_m, lap_time_ms as f32, self.cfg.step_m)
        } else {
            None
        };

        Some(LapRecord {
            id: Uuid::new_v4(),
            session_id: self.session_id,
            car,
            track,
            layout,
            lap_number: lap.lap_number,
            lap_time_ms,
            sectors_ms: sectors,
            valid: invalid_reason.is_none(),
            invalid_reason,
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
