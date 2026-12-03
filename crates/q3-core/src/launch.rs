//! Préparation d'une session d'événement : `cfg/race.ini` et `cfg/assists.ini`, les deux
//! fichiers qu'Assetto Corsa lit au démarrage de `acs.exe` (ceux qu'écrivent aussi le
//! lanceur officiel et Content Manager).

use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// Aide à trois états, comme dans le jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Assist {
    Off,
    #[default]
    Factory,
    On,
}

impl Assist {
    fn ini(self) -> u8 {
        match self {
            Assist::Off => 0,
            Assist::Factory => 1,
            Assist::On => 2,
        }
    }
}

/// Évolution de l'adhérence (section `[DYNAMIC_TRACK]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grip {
    pub preset: String,
    pub start: f32,
    pub randomness: f32,
    pub lap_gain: f32,
    pub transfer: f32,
}

impl Default for Grip {
    fn default() -> Self {
        Self { preset: "optimum".into(), start: 100.0, randomness: 0.0, lap_gain: 1.0, transfer: 100.0 }
    }
}

/// Préréglages d'adhérence du jeu : (nom, départ %, variabilité, tours pour +1 %, report %).
pub const GRIP_PRESETS: &[(&str, f32, f32, f32, f32)] = &[
    ("dusty", 86.0, 1.0, 30.0, 50.0),
    ("old", 89.0, 3.0, 50.0, 80.0),
    ("slow", 96.0, 1.0, 300.0, 80.0),
    ("green", 95.0, 2.0, 132.0, 90.0),
    ("fast", 98.0, 2.0, 700.0, 80.0),
    ("optimum", 100.0, 0.0, 1.0, 100.0),
];

/// Conditions d'un événement, choisies par son créateur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    pub session_minutes: u32,
    /// Heure de la journée, « HH:MM ».
    pub time: String,
    pub time_mult: f32,
    pub weather: String,
    pub ambient: f32,
    pub road: f32,
    pub wind_min: f32,
    pub wind_max: f32,
    pub wind_dir: f32,
    pub grip: Grip,
    pub abs: Assist,
    pub tc: Assist,
    /// Contrôle de stabilité, %.
    pub stability: f32,
    pub auto_clutch: bool,
    pub auto_shifter: bool,
    pub auto_blip: bool,
    pub ideal_line: bool,
    /// Multiplicateur de consommation (0 = sans consommation, 1 = réaliste).
    pub fuel_rate: f32,
    /// Multiplicateur d'usure des pneus (0 = sans usure, 1 = réaliste).
    pub tyre_wear: f32,
    /// Dégâts mécaniques, %.
    pub damage: f32,
    pub tyre_blankets: bool,
    pub visual_damage: bool,
    pub slipstream: f32,
}

impl Default for Conditions {
    fn default() -> Self {
        Self {
            session_minutes: 60,
            time: "14:00".into(),
            time_mult: 1.0,
            weather: "3_clear".into(),
            ambient: 24.0,
            road: 31.0,
            wind_min: 0.0,
            wind_max: 0.0,
            wind_dir: 0.0,
            grip: Grip::default(),
            abs: Assist::Factory,
            tc: Assist::Factory,
            stability: 0.0,
            auto_clutch: false,
            auto_shifter: false,
            auto_blip: true,
            ideal_line: false,
            fuel_rate: 0.0,
            tyre_wear: 0.0,
            damage: 0.0,
            tyre_blankets: true,
            visual_damage: true,
            slipstream: 1.0,
        }
    }
}

/// Angle du soleil d'AC : 0 à 13 h, 16° par heure (8 h = −80, 18 h = +80).
pub fn sun_angle(time: &str) -> f32 {
    let mut it = time.split(':');
    let h: f32 = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(14.0);
    let m: f32 = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
    ((h + m / 60.0) - 13.0) * 16.0
}

/// Ce que lance le Quick Play : l'événement, plus les choix propres au pilote.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Launch {
    pub car: String,
    pub skin: String,
    pub track: String,
    pub layout: String,
    pub driver_name: String,
    pub conditions: Conditions,
}

fn b(v: bool) -> u8 {
    v as u8
}

pub fn race_ini(l: &Launch) -> String {
    let c = &l.conditions;
    let preset = GRIP_PRESETS.iter().position(|p| p.0 == c.grip.preset);
    let mut s = String::new();
    let _ = writeln!(s, "[HEADER]\nVERSION=2\n");
    let _ = writeln!(
        s,
        "[RACE]\nTRACK={}\nCONFIG_TRACK={}\nMODEL={}\nMODEL_CONFIG=\nCARS=1\nAI_LEVEL=98\nFIXED_SETUP=0\nPENALTIES=0\nJUMP_START_PENALTY=0\nDRIFT_MODE=0\nRACE_LAPS=0\nSKIN={}\n",
        l.track, l.layout, l.car, l.skin
    );
    let _ = writeln!(
        s,
        "[CAR_0]\nMODEL=-\nMODEL_CONFIG=\nSKIN={}\nSETUP=\nDRIVER_NAME={}\nNATIONALITY=France\nNATION_CODE=FRA\nBALLAST=0\nRESTRICTOR=0\n",
        l.skin, l.driver_name
    );
    let _ = writeln!(
        s,
        "[SESSION_0]\nNAME=Practice\nTYPE=1\nDURATION_MINUTES={}\nSPAWN_SET=PIT\n",
        c.session_minutes
    );
    let _ = writeln!(s, "[LIGHTING]\nSUN_ANGLE={:.2}\nTIME_MULT={:.1}\nCLOUD_SPEED=0.200\n", sun_angle(&c.time), c.time_mult);
    let _ = writeln!(s, "[WEATHER]\nNAME={}\n", c.weather);
    let _ = writeln!(s, "[TEMPERATURE]\nAMBIENT={:.0}\nROAD={:.0}\n", c.ambient, c.road);
    let _ = writeln!(
        s,
        "[WIND]\nSPEED_KMH_MIN={:.0}\nSPEED_KMH_MAX={:.0}\nDIRECTION_DEG={:.0}\n",
        c.wind_min, c.wind_max, c.wind_dir
    );
    let _ = writeln!(s, "[DYNAMIC_TRACK]");
    if let Some(p) = preset {
        let _ = writeln!(s, "PRESET={p}");
    }
    let _ = writeln!(
        s,
        "SESSION_START={:.0}\nRANDOMNESS={:.0}\nLAP_GAIN={:.0}\nSESSION_TRANSFER={:.0}\n",
        c.grip.start, c.grip.randomness, c.grip.lap_gain, c.grip.transfer
    );
    // Limites de piste non jugées (fair-play) : ni pénalité, ni tour invalidé par le jeu
    // (invalide au-delà de N roues dehors : 4 ne peut jamais être dépassé).
    let _ = writeln!(s, "[LAP_INVALIDATOR]\nALLOWED_TYRES_OUT=4\n");
    let _ = writeln!(s, "[GROOVE]\nVIRTUAL_LAPS=10\nMAX_LAPS=30\nSTARTING_LAPS=0\n");
    let _ = writeln!(s, "[GHOST_CAR]\nRECORDING=0\nPLAYING=0\nLOAD=0\nFILE=\nENABLED=0\nSECONDS_ADVANTAGE=0\n");
    let _ = writeln!(s, "[REMOTE]\nACTIVE=0\n\n[REPLAY]\nACTIVE=0\nFILENAME=\n\n[BENCHMARK]\nACTIVE=0\n\n[OPTIONS]\nUSE_MPH=0");
    s.replace('\n', "\r\n")
}

pub fn assists_ini(c: &Conditions) -> String {
    format!(
        "[ASSISTS]\r\nIDEAL_LINE={}\r\nAUTO_BLIP={}\r\nSTABILITY_CONTROL={:.0}\r\nAUTO_BRAKE=0\r\nAUTO_SHIFTER={}\r\nABS={}\r\nTRACTION_CONTROL={}\r\nAUTO_CLUTCH={}\r\nVISUALDAMAGE={}\r\nDAMAGE={:.0}\r\nFUEL_RATE={}\r\nTYRE_WEAR={}\r\nTYRE_BLANKETS={}\r\nSLIPSTREAM={}\r\n",
        b(c.ideal_line),
        b(c.auto_blip),
        c.stability,
        b(c.auto_shifter),
        c.abs.ini(),
        c.tc.ini(),
        b(c.auto_clutch),
        b(c.visual_damage),
        c.damage,
        c.fuel_rate,
        c.tyre_wear,
        b(c.tyre_blankets),
        c.slipstream,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun() {
        assert_eq!(sun_angle("13:00"), 0.0);
        assert_eq!(sun_angle("08:00"), -80.0);
        assert_eq!(sun_angle("18:00"), 80.0);
        assert_eq!(sun_angle("14:30"), 24.0);
    }

    #[test]
    fn files() {
        let c: Conditions = serde_json::from_str(r#"{"time":"16:00","abs":"off","tc":"on","damage":50,"grip":{"preset":"green","start":95,"randomness":2,"lap_gain":132,"transfer":90}}"#).unwrap();
        // Champs absents : valeurs par défaut.
        assert_eq!(c.session_minutes, 60);
        let l = Launch { car: "ks_porsche_911_gt3_r_2016".into(), skin: "white".into(), track: "ks_vallelunga".into(), layout: "club_circuit".into(), driver_name: "Marceau".into(), conditions: c.clone() };
        let r = race_ini(&l);
        assert!(r.contains("TRACK=ks_vallelunga\r\nCONFIG_TRACK=club_circuit\r\nMODEL=ks_porsche_911_gt3_r_2016"));
        assert!(r.contains("SUN_ANGLE=48.00"));
        assert!(r.contains("PENALTIES=0\r\n"));
        assert!(r.contains("[LAP_INVALIDATOR]\r\nALLOWED_TYRES_OUT=4\r\n"));
        assert!(r.contains("PRESET=3\r\nSESSION_START=95\r\nRANDOMNESS=2\r\nLAP_GAIN=132\r\nSESSION_TRANSFER=90"));
        assert!(r.contains("[SESSION_0]\r\nNAME=Practice\r\nTYPE=1\r\nDURATION_MINUTES=60\r\nSPAWN_SET=PIT"));
        let a = assists_ini(&c);
        assert!(a.contains("ABS=0\r\nTRACTION_CONTROL=2"));
        assert!(a.contains("DAMAGE=50\r\nFUEL_RATE=0\r\nTYRE_WEAR=0\r\nTYRE_BLANKETS=1"));
    }
}
