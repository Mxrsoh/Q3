//! Structures de la mémoire partagée d'Assetto Corsa (`acpmf_physics`, `acpmf_graphics`,
//! `acpmf_static`), d'après le `SharedFileOut.h` publié par Kunos (alignement 4 octets,
//! `wchar_t` = 2 octets sous Windows). Seul le préfixe utile de chaque page est déclaré :
//! lire un préfixe d'une page plus longue est sans risque.

use crate::frame::{Aids, Frame, GameStatus};

pub const PHYSICS_NAME: &str = "Local\\acpmf_physics";
pub const GRAPHICS_NAME: &str = "Local\\acpmf_graphics";
pub const STATIC_NAME: &str = "Local\\acpmf_static";

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Physics {
    pub packet_id: i32,
    pub gas: f32,
    pub brake: f32,
    pub fuel: f32,
    /// 0 = R, 1 = N, 2 = 1re…
    pub gear: i32,
    pub rpms: i32,
    pub steer_angle: f32,
    pub speed_kmh: f32,
    pub velocity: [f32; 3],
    /// [latéral, vertical, longitudinal], en g.
    pub acc_g: [f32; 3],
    pub wheel_slip: [f32; 4],
    pub wheel_load: [f32; 4],
    pub wheels_pressure: [f32; 4],
    pub wheel_angular_speed: [f32; 4],
    pub tyre_wear: [f32; 4],
    pub tyre_dirty_level: [f32; 4],
    pub tyre_core_temperature: [f32; 4],
    pub camber_rad: [f32; 4],
    pub suspension_travel: [f32; 4],
    pub drs: f32,
    pub tc: f32,
    pub heading: f32,
    pub pitch: f32,
    pub roll: f32,
    pub cg_height: f32,
    pub car_damage: [f32; 5],
    pub number_of_tyres_out: i32,
    pub pit_limiter_on: i32,
    pub abs: f32,
    pub kers_charge: f32,
    pub kers_input: f32,
    pub auto_shifter_on: i32,
    pub ride_height: [f32; 2],
    pub turbo_boost: f32,
    pub ballast: f32,
    pub air_density: f32,
    pub air_temp: f32,
    pub road_temp: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Graphics {
    pub packet_id: i32,
    /// 0 = OFF, 1 = REPLAY, 2 = LIVE, 3 = PAUSE
    pub status: i32,
    pub session: i32,
    pub current_time: [u16; 15],
    pub last_time: [u16; 15],
    pub best_time: [u16; 15],
    pub split: [u16; 15],
    pub completed_laps: i32,
    pub position: i32,
    pub i_current_time: i32,
    pub i_last_time: i32,
    pub i_best_time: i32,
    pub session_time_left: f32,
    pub distance_traveled: f32,
    pub is_in_pit: i32,
    pub current_sector_index: i32,
    pub last_sector_time: i32,
    pub number_of_laps: i32,
    pub tyre_compound: [u16; 33],
    pub replay_time_multiplier: f32,
    pub normalized_car_position: f32,
    pub car_coordinates: [f32; 3],
    pub penalty_time: f32,
    pub flag: i32,
    pub ideal_line_on: i32,
    pub is_in_pit_lane: i32,
    pub surface_grip: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Static {
    pub sm_version: [u16; 15],
    pub ac_version: [u16; 15],
    pub number_of_sessions: i32,
    pub num_cars: i32,
    pub car_model: [u16; 33],
    pub track: [u16; 33],
    pub player_name: [u16; 33],
    pub player_surname: [u16; 33],
    pub player_nick: [u16; 33],
    pub sector_count: i32,
    pub max_torque: f32,
    pub max_power: f32,
    pub max_rpm: i32,
    pub max_fuel: f32,
    pub suspension_max_travel: [f32; 4],
    pub tyre_radius: [f32; 4],
    pub max_turbo_boost: f32,
    pub deprecated_1: f32,
    pub deprecated_2: f32,
    pub penalties_enabled: i32,
    pub aid_fuel_rate: f32,
    pub aid_tire_rate: f32,
    pub aid_mechanical_damage: f32,
    pub aid_allow_tyre_blankets: i32,
    pub aid_stability: f32,
    pub aid_auto_clutch: i32,
    pub aid_auto_blip: i32,
    pub has_drs: i32,
    pub has_ers: i32,
    pub has_kers: i32,
    pub kers_max_j: f32,
    pub engine_brake_settings_count: i32,
    pub ers_power_controller_count: i32,
    pub track_spline_length: f32,
    pub track_configuration: [u16; 33],
}

/// Décode une chaîne UTF-16 terminée par un zéro.
pub fn wstr(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

/// Assemble les trois pages en une trame normalisée.
pub fn to_frame(p: &Physics, g: &Graphics, s: &Static) -> Frame {
    let status = match g.status {
        1 => GameStatus::Replay,
        2 => GameStatus::Live,
        3 => GameStatus::Pause,
        _ => GameStatus::Off,
    };
    Frame {
        status,
        car: wstr(&s.car_model),
        track: wstr(&s.track),
        layout: wstr(&s.track_configuration),
        track_length_m: s.track_spline_length,
        sector_count: s.sector_count,
        completed_laps: g.completed_laps,
        current_time_ms: g.i_current_time,
        last_time_ms: g.i_last_time,
        best_time_ms: g.i_best_time,
        normalized_pos: g.normalized_car_position,
        sector_index: g.current_sector_index,
        last_sector_time_ms: g.last_sector_time,
        is_in_pit: g.is_in_pit != 0,
        is_in_pit_lane: g.is_in_pit_lane != 0,
        tyres_out: p.number_of_tyres_out,
        speed_kmh: p.speed_kmh,
        gas: p.gas,
        brake: p.brake,
        steer: p.steer_angle,
        gear: p.gear - 1,
        rpm: p.rpms,
        x: g.car_coordinates[0],
        y: g.car_coordinates[1],
        z: g.car_coordinates[2],
        acc_lat: p.acc_g[0],
        acc_lon: p.acc_g[2],
        air_temp: p.air_temp,
        road_temp: p.road_temp,
        surface_grip: g.surface_grip,
        aids: Aids {
            fuel_rate: s.aid_fuel_rate,
            tyre_wear_rate: s.aid_tire_rate,
            damage: s.aid_mechanical_damage,
            tyre_blankets: s.aid_allow_tyre_blankets != 0,
            stability: s.aid_stability,
            auto_clutch: s.aid_auto_clutch != 0,
            auto_blip: s.aid_auto_blip != 0,
            penalties: s.penalties_enabled != 0,
        },
        abs: p.abs,
        tc: p.tc,
        ideal_line: g.ideal_line_on != 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// Décalages attendus d'après l'en-tête de Kunos : une erreur ici décalerait toutes
    /// les lectures, d'où ce verrou.
    #[test]
    fn offsets_graphics() {
        assert_eq!(offset_of!(Graphics, completed_laps), 132);
        assert_eq!(offset_of!(Graphics, i_current_time), 140);
        assert_eq!(offset_of!(Graphics, i_best_time), 148);
        assert_eq!(offset_of!(Graphics, is_in_pit), 160);
        assert_eq!(offset_of!(Graphics, tyre_compound), 176);
        assert_eq!(offset_of!(Graphics, replay_time_multiplier), 244);
        assert_eq!(offset_of!(Graphics, normalized_car_position), 248);
        assert_eq!(offset_of!(Graphics, car_coordinates), 252);
        assert_eq!(offset_of!(Graphics, is_in_pit_lane), 276);
        assert_eq!(size_of::<Graphics>(), 284);
    }

    #[test]
    fn offsets_physics() {
        assert_eq!(offset_of!(Physics, speed_kmh), 28);
        assert_eq!(offset_of!(Physics, acc_g), 44);
        assert_eq!(offset_of!(Physics, car_damage), 224);
        assert_eq!(offset_of!(Physics, number_of_tyres_out), 244);
        assert_eq!(offset_of!(Physics, air_temp), 288);
        assert_eq!(offset_of!(Physics, road_temp), 292);
    }

    #[test]
    fn offsets_static() {
        assert_eq!(offset_of!(Static, car_model), 68);
        assert_eq!(offset_of!(Static, track), 134);
        assert_eq!(offset_of!(Static, sector_count), 400);
        assert_eq!(offset_of!(Static, penalties_enabled), 464);
        assert_eq!(offset_of!(Static, track_spline_length), 520);
        assert_eq!(offset_of!(Static, track_configuration), 524);
    }

    #[test]
    fn decode_wstr() {
        let mut b = [0u16; 33];
        for (i, c) in "ks_vallelunga".encode_utf16().enumerate() {
            b[i] = c;
        }
        assert_eq!(wstr(&b), "ks_vallelunga");
    }
}
