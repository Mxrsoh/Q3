//! Trame normalisée : ce que l'enregistreur consomme, indépendamment de la source
//! (mémoire partagée d'Assetto Corsa ou simulateur).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameStatus {
    Off,
    Replay,
    Live,
    Pause,
}

/// Une lecture instantanée de l'état de la voiture et de la session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frame {
    pub status: GameStatus,
    /// Identifiants AC (dossier de la voiture, du circuit, de la configuration).
    pub car: String,
    pub track: String,
    pub layout: String,
    /// Longueur de la spline du circuit, en m.
    pub track_length_m: f32,
    pub sector_count: i32,

    pub completed_laps: i32,
    /// Temps du tour en cours, en ms.
    pub current_time_ms: i32,
    /// Dernier tour bouclé, en ms.
    pub last_time_ms: i32,
    /// Meilleur tour retenu par le jeu, en ms (0 si aucun).
    pub best_time_ms: i32,
    /// Position normalisée sur le tour, dans [0, 1).
    pub normalized_pos: f32,
    pub sector_index: i32,
    /// Temps du dernier secteur bouclé, en ms.
    pub last_sector_time_ms: i32,
    pub is_in_pit: bool,
    pub is_in_pit_lane: bool,
    pub tyres_out: i32,

    pub speed_kmh: f32,
    /// Pédales dans [0, 1].
    pub gas: f32,
    pub brake: f32,
    /// Volant dans [-1, 1].
    pub steer: f32,
    /// -1 = R, 0 = N, 1 = 1re…
    pub gear: i32,
    pub rpm: i32,
    /// Coordonnées monde, en m (plan horizontal = x, z).
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Accélérations, en g.
    pub acc_lat: f32,
    pub acc_lon: f32,

    pub air_temp: f32,
    pub road_temp: f32,
    pub surface_grip: f32,

    /// Réglages de réalisme et d'aides de la session (page statique d'AC).
    pub aids: Aids,
    /// Niveau d'ABS et d'antipatinage actifs (0 = coupé).
    pub abs: f32,
    pub tc: f32,
    pub ideal_line: bool,
}

/// Réglages de la session tels que le jeu les applique.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Aids {
    pub fuel_rate: f32,
    pub tyre_wear_rate: f32,
    pub damage: f32,
    pub tyre_blankets: bool,
    pub stability: f32,
    pub auto_clutch: bool,
    pub auto_blip: bool,
    pub penalties: bool,
}
