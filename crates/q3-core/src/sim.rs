//! Simulateur de session : un circuit fermé, un profil de vitesse physique (adhérence
//! latérale, accélération, freinage) et un pilote qui varie d'un tour à l'autre. Il sert à
//! développer et tester sans Assetto Corsa, et à produire les données de démonstration.

use crate::frame::{Aids, Frame, GameStatus};
use crate::shm::FrameSource;

const G: f32 = 9.81;
const DT: f32 = 1.0 / 60.0;

/// Générateur pseudo-aléatoire déterministe (LCG 64 bits).
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407))
    }
    /// Uniforme dans [0, 1).
    pub fn uniform(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / ((1u64 << 24) as f32)
    }
    /// Uniforme dans [-1, 1).
    pub fn sym(&mut self) -> f32 {
        2.0 * self.uniform() - 1.0
    }
}

/// Circuit fermé discrétisé par abscisse curviligne.
#[derive(Debug, Clone)]
pub struct Track {
    pub length_m: f32,
    pub ds: f32,
    pub x: Vec<f32>,
    pub z: Vec<f32>,
    /// Courbure signée, en 1/m.
    pub kappa: Vec<f32>,
}

impl Track {
    /// Circuit de démonstration (~3,8 km) : lignes droites et arcs de cercle, refermé par
    /// une correction linéaire du résidu de fermeture (moins de 1 m).
    pub fn demo() -> Self {
        // (longueur de ligne droite, m) ou (rayon, m ; angle, °), angle positif à droite.
        enum Seg {
            S(f32),
            A(f32, f32),
        }
        use Seg::*;
        let segs = [
            S(700.0), A(35.0, 90.0), S(220.0), A(120.0, -45.0), A(90.0, 60.0), S(756.07),
            A(25.0, 120.0), S(180.0), A(60.0, -60.0), A(60.0, 60.0), S(832.70), A(150.0, 45.0),
            S(250.0), A(45.0, 90.0), S(200.0), A(80.0, -30.0), A(70.0, 30.0),
        ];
        let ds = 1.0f32;
        let (mut x, mut z, mut h) = (vec![0.0f32], vec![0.0f32], 0.0f32);
        let push = |h: f32, step: f32, x: &mut Vec<f32>, z: &mut Vec<f32>| {
            let (px, pz) = (*x.last().unwrap(), *z.last().unwrap());
            x.push(px + step * h.cos());
            z.push(pz + step * h.sin());
        };
        for seg in segs.iter() {
            match *seg {
                S(len) => {
                    let n = (len / ds).round() as usize;
                    for _ in 0..n {
                        push(h, ds, &mut x, &mut z);
                    }
                }
                A(r, deg) => {
                    let a = deg.to_radians();
                    let n = (r * a.abs() / ds).round().max(1.0) as usize;
                    let dh = a / n as f32;
                    for _ in 0..n {
                        h += dh;
                        push(h, r * dh.abs(), &mut x, &mut z);
                    }
                }
            }
        }
        // Le dernier point rejoint le premier : on le retire et on répartit le résidu.
        let (ex, ez) = (x.pop().unwrap(), z.pop().unwrap());
        let n = x.len();
        for i in 0..n {
            let k = i as f32 / n as f32;
            x[i] -= ex * k;
            z[i] -= ez * k;
        }
        let length = n as f32 * ds;
        let heading: Vec<f32> = (0..n)
            .map(|i| {
                let j = (i + 1) % n;
                (z[j] - z[i]).atan2(x[j] - x[i])
            })
            .collect();
        let raw: Vec<f32> = (0..n)
            .map(|i| {
                let mut d = heading[(i + 1) % n] - heading[i];
                while d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                while d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                d / ds
            })
            .collect();
        // Courbure lissée sur ±8 m (raccord progressif entre droite et virage).
        let w = (8.0 / ds) as isize;
        let kappa = (0..n as isize)
            .map(|i| {
                let mut s = 0.0;
                for k in -w..=w {
                    s += raw[(i + k).rem_euclid(n as isize) as usize];
                }
                s / (2 * w + 1) as f32
            })
            .collect();
        Self { length_m: length, ds, x, z, kappa }
    }

    pub fn len(&self) -> usize {
        self.x.len()
    }

    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }
}

/// Caractéristiques d'un pilote virtuel.
#[derive(Debug, Clone)]
pub struct DriverModel {
    /// Accélération latérale exploitée, en g.
    pub lat_g: f32,
    /// Décélération au freinage, en g.
    pub brake_g: f32,
    /// Accélération à basse vitesse, en g.
    pub accel_g: f32,
    /// Vitesse de pointe, en km/h.
    pub vmax_kmh: f32,
    /// Dispersion d'un tour à l'autre (fraction).
    pub consistency: f32,
    pub seed: u64,
}

impl DriverModel {
    pub fn a() -> Self {
        Self { lat_g: 1.64, brake_g: 1.38, accel_g: 0.62, vmax_kmh: 262.0, consistency: 0.012, seed: 7 }
    }
    pub fn b() -> Self {
        Self { lat_g: 1.56, brake_g: 1.62, accel_g: 0.64, vmax_kmh: 266.0, consistency: 0.016, seed: 42 }
    }
}

/// Profil de vitesse (m/s) d'un tour pour un pilote, avec ses erreurs du tour.
fn speed_profile(track: &Track, d: &DriverModel, rng: &mut Rng) -> Vec<f32> {
    let n = track.len();
    let vmax = d.vmax_kmh / 3.6;
    // Variation locale de l'adhérence exploitée : erreurs et prises de risque du tour.
    let phase1 = rng.uniform() * std::f32::consts::TAU;
    let phase2 = rng.uniform() * std::f32::consts::TAU;
    let global = 1.0 + d.consistency * rng.sym();
    let brake_k = 1.0 + 2.0 * d.consistency * rng.sym();
    let lim: Vec<f32> = (0..n)
        .map(|i| {
            let u = i as f32 / n as f32 * std::f32::consts::TAU;
            let local = 1.0 + d.consistency * (0.8 * (3.0 * u + phase1).sin() + 0.6 * (7.0 * u + phase2).sin());
            let k = track.kappa[i].abs().max(1e-5);
            ((d.lat_g * global * local * G) / k).sqrt().min(vmax)
        })
        .collect();
    let mut v = lim.clone();
    // Passes avant (accélération limitée par la traînée) puis arrière (freinage), deux
    // tours pour que le profil se raccorde sur la ligne.
    for _ in 0..2 {
        for i in 0..n {
            let j = (i + 1) % n;
            let a = d.accel_g * G * (1.0 - (v[i] / vmax).powi(2)).max(0.0);
            v[j] = v[j].min((v[i] * v[i] + 2.0 * a * track.ds).sqrt());
        }
    }
    for _ in 0..2 {
        for i in (0..n).rev() {
            let j = (i + 1) % n;
            v[i] = v[i].min((v[j] * v[j] + 2.0 * d.brake_g * brake_k * G * track.ds).sqrt());
        }
    }
    v
}

/// Déroulé de session : tour de mise en route, tours lancés, une coupe, un Active Reset,
/// rentrée aux stands.
#[derive(Debug, Clone)]
pub struct SimSession {
    pub track: Track,
    driver: DriverModel,
    rng: Rng,
    profile: Vec<f32>,
    pub car: String,
    pub track_id: String,
    pub layout: String,
    /// Abscisse dans le tour courant, en m.
    s: f32,
    /// Temps du tour selon le jeu, en s (f64 : pas de dérive sur une longue session).
    lap_t: f64,
    completed: i32,
    best_ms: i32,
    last_ms: i32,
    last_sector_ms: i32,
    sector: i32,
    sector_start_t: f64,
    /// Nombre de tours complets à rouler avant de rentrer.
    pub planned_laps: i32,
    /// Tour (numéro 1-basé) sur lequel le pilote coupe un virage.
    pub cut_lap: i32,
    cut_now: bool,
    /// Tour (numéro AC 1-basé) sur lequel le pilote rate son tour et se téléporte avant la
    /// ligne (Active Reset) : comme AC, le chrono du jeu continue et le passage suivant
    /// n'est pas compté. 0 = jamais.
    pub reset_lap: i32,
    reset_done: bool,
    ac_skip: bool,
    /// Temps de session, en s.
    session_t: f64,
    /// Instants (ms de session) des passages de ligne et des téléportations : la vérité
    /// terrain des tests.
    pub line_times: Vec<f64>,
    pub reset_times: Vec<f64>,
    finished: bool,
    in_pit_lane: bool,
    /// Pédales filtrées (réponse du pilote, constante de temps ~0,1 s).
    gas_f: f32,
    brake_f: f32,
}

impl SimSession {
    pub fn new(driver: DriverModel, planned_laps: i32) -> Self {
        let track = Track::demo();
        let mut rng = Rng::new(driver.seed);
        let profile = speed_profile(&track, &driver, &mut rng);
        let start = 0.93 * track.length_m;
        Self {
            track,
            driver,
            rng,
            profile,
            car: "ks_porsche_911_gt3_r_2016".into(),
            track_id: "q3_demo".into(),
            layout: "".into(),
            s: start,
            lap_t: 0.0,
            completed: 0,
            best_ms: 0,
            last_ms: 0,
            last_sector_ms: 0,
            sector: 2,
            sector_start_t: 0.0,
            planned_laps,
            cut_lap: 3,
            cut_now: false,
            reset_lap: 4,
            reset_done: false,
            ac_skip: false,
            session_t: 0.0,
            line_times: Vec::new(),
            reset_times: Vec::new(),
            finished: false,
            in_pit_lane: true,
            gas_f: 0.0,
            brake_f: 0.0,
        }
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    fn idx(&self, s: f32) -> usize {
        ((s / self.track.ds) as usize).min(self.track.len() - 1)
    }

    /// Avance d'un pas de 1/60 s et renvoie la trame correspondante.
    pub fn step(&mut self) -> Frame {
        let l = self.track.length_m;
        let i = self.idx(self.s);
        let n = self.track.len();
        let mut v = self.profile[i];
        // Rentrée aux stands : limiteur à 60 km/h sur la fin du dernier tour.
        let lap_no = self.completed + 1;
        let pit_in = lap_no > self.planned_laps && self.s > 0.88 * l;
        if pit_in || (self.in_pit_lane && self.completed == 0) {
            v = v.min(60.0 / 3.6);
        }
        if self.finished {
            v = 0.0;
        }
        let v_next = self.profile[(i + 1) % n];
        let a_long = (v_next * v_next - v * v) / (2.0 * self.track.ds);
        self.s += v * DT;
        self.lap_t += DT as f64;
        self.session_t += DT as f64;

        // Active Reset à mi-tour : retour 7 % avant la ligne, le chrono d'AC continue.
        if lap_no == self.reset_lap && !self.reset_done && self.s > 0.5 * l && self.s < l {
            self.reset_done = true;
            self.ac_skip = true;
            self.s = 0.93 * l;
            self.reset_times.push(self.session_t * 1000.0);
        }

        // Sortie de la voie des stands au tour de mise en route.
        if self.completed == 0 && self.s > 0.98 * l {
            self.in_pit_lane = false;
        }
        if pit_in {
            self.in_pit_lane = true;
            if self.s > 0.97 * l {
                self.finished = true;
            }
        }

        // Passage de la ligne.
        if self.s >= l {
            // Instant exact du passage (vitesse constante sur la trame).
            let over = if v > 0.0 { ((self.s - l) / v) as f64 } else { 0.0 };
            self.line_times.push((self.session_t - over) * 1000.0);
        }
        if self.s >= l && self.ac_skip {
            // Passage après une téléportation : AC ne compte pas le tour.
            self.s -= l;
            self.ac_skip = false;
        } else if self.s >= l && !self.finished {
            self.s -= l;
            let lap_ms = (self.lap_t * 1000.0).round() as i32;
            let valid = !(lap_no == self.cut_lap);
            self.completed += 1;
            self.last_ms = lap_ms;
            if valid && self.completed > 1 && (self.best_ms == 0 || lap_ms < self.best_ms) {
                self.best_ms = lap_ms;
            }
            self.last_sector_ms = ((self.lap_t - self.sector_start_t) * 1000.0).round() as i32;
            self.lap_t = 0.0;
            self.sector = 0;
            self.sector_start_t = 0.0;
            self.profile = speed_profile(&self.track, &self.driver, &mut self.rng);
        } else if self.s >= l && self.completed == 0 {
            self.s -= l;
        }

        // Secteurs au tiers et aux deux tiers.
        let frac = self.s / l;
        let sec = if frac < 1.0 / 3.0 { 0 } else if frac < 2.0 / 3.0 { 1 } else { 2 };
        if sec != self.sector && sec == self.sector + 1 {
            self.last_sector_ms = ((self.lap_t - self.sector_start_t) * 1000.0).round() as i32;
            self.sector_start_t = self.lap_t;
            self.sector = sec;
        }

        // Coupe : trois roues hors piste dans le deuxième secteur du tour prévu.
        self.cut_now = self.completed + 1 == self.cut_lap && frac > 0.45 && frac < 0.452;

        let j = self.idx(self.s);
        let kappa = self.track.kappa[j];
        let a_acc = self.driver.accel_g * G;
        // Gaz continu (pas de bascule autour d'un seuil) ; frein dégressif en fin de zone.
        let gas = if self.finished || a_long < -0.5 { 0.0 } else { (0.3 + 1.4 * a_long / a_acc).clamp(0.0, 1.0) };
        let v_ahead = self.profile[(i + 40) % n];
        let trail = ((v - v_ahead) / 8.0).clamp(0.35, 1.0);
        let brake = if a_long < -0.5 { (trail * -a_long / (self.driver.brake_g * G)).clamp(0.0, 1.0) } else { 0.0 };
        let alpha = DT / (0.1 + DT);
        self.gas_f += alpha * (gas - self.gas_f);
        self.brake_f += alpha * (brake - self.brake_f);
        let (gas, brake) = (self.gas_f, self.brake_f);
        let kmh = v * 3.6;
        let gear = [70.0, 105.0, 140.0, 175.0, 212.0, f32::MAX].iter().position(|&lim| kmh < lim).unwrap_or(5) as i32 + 1;
        let lo = [0.0, 70.0, 105.0, 140.0, 175.0, 212.0][(gear - 1) as usize];
        let hi = [70.0, 105.0, 140.0, 175.0, 212.0, 270.0][(gear - 1) as usize];
        let rpm = 3800.0 + (kmh - lo) / (hi - lo) * 3600.0;

        Frame {
            status: GameStatus::Live,
            car: self.car.clone(),
            track: self.track_id.clone(),
            layout: self.layout.clone(),
            track_length_m: l,
            sector_count: 3,
            completed_laps: self.completed,
            current_time_ms: (self.lap_t * 1000.0).round() as i32,
            last_time_ms: self.last_ms,
            best_time_ms: self.best_ms,
            normalized_pos: (self.s / l).rem_euclid(1.0),
            sector_index: sec,
            last_sector_time_ms: self.last_sector_ms,
            is_in_pit: self.finished,
            is_in_pit_lane: self.in_pit_lane,
            tyres_out: if self.cut_now { 3 } else { 0 },
            speed_kmh: kmh,
            gas,
            brake,
            steer: (kappa * 22.0).clamp(-1.0, 1.0),
            gear: if self.finished { 0 } else { gear },
            rpm: rpm as i32,
            x: self.track.x[j],
            y: 0.0,
            z: self.track.z[j],
            acc_lat: v * v * kappa / G,
            acc_lon: a_long / G,
            air_temp: 24.0,
            road_temp: 31.0,
            surface_grip: 1.0,
            // Réglages « duel » : sans conso, sans usure, sans dégâts, couvertures chauffantes.
            aids: Aids { fuel_rate: 0.0, tyre_wear_rate: 0.0, damage: 0.0, tyre_blankets: true, stability: 0.0, auto_clutch: false, auto_blip: true, penalties: true },
            abs: 0.6,
            tc: 0.0,
            ideal_line: false,
        }
    }
}

/// Source simulée pour l'application : avance de `speed_factor` pas par lecture.
pub struct SimSource {
    pub session: SimSession,
    pub speed_factor: u32,
    driver: DriverModel,
    laps: i32,
}

impl SimSource {
    pub fn new(driver: DriverModel, laps: i32, speed_factor: u32) -> Self {
        Self { session: SimSession::new(driver.clone(), laps), speed_factor: speed_factor.max(1), driver, laps }
    }

    pub fn frames_per_tick(&self) -> u32 {
        self.speed_factor
    }
}

impl FrameSource for SimSource {
    fn read(&mut self) -> Option<Frame> {
        if self.session.finished() {
            // Nouvelle session après la rentrée aux stands.
            self.driver.seed = self.driver.seed.wrapping_add(1);
            self.session = SimSession::new(self.driver.clone(), self.laps);
        }
        Some(self.session.step())
    }

    fn name(&self) -> &'static str {
        "simulation"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::{LapKind, LapRecorder, RecorderConfig};

    #[test]
    fn demo_track_is_plausible() {
        let t = Track::demo();
        assert!(t.length_m > 2500.0 && t.length_m < 5000.0, "longueur {}", t.length_m);
        let min_r = t.kappa.iter().map(|k| 1.0 / k.abs().max(1e-6)).fold(f32::MAX, f32::min);
        assert!(min_r > 15.0, "rayon mini {min_r}");
    }

    #[test]
    fn session_produces_expected_laps() {
        let mut sim = SimSession::new(DriverModel::a(), 5);
        let mut rec = LapRecorder::new(RecorderConfig::default());
        let mut laps = Vec::new();
        for _ in 0..60 * 60 * 15 {
            let f = sim.step();
            if let Some(l) = rec.feed(&f) {
                laps.push(l);
            }
            if sim.finished() {
                break;
            }
        }
        for _ in 0..60 {
            if let Some(l) = rec.feed(&sim.step()) {
                laps.push(l);
            }
        }
        // Vérité terrain : tours de ligne à ligne sans téléportation entre les deux.
        let expected: Vec<f64> = sim
            .line_times
            .windows(2)
            .filter(|w| !sim.reset_times.iter().any(|r| *r > w[0] && *r < w[1]))
            .map(|w| w[1] - w[0])
            .collect();
        let got: Vec<_> = laps.iter().map(|l| (l.lap_number, l.kind, l.lap_time_ms)).collect();
        // Mise en route jusqu'à la ligne (non chronométrée), tours AC 2 et 3 (le 3 coupé,
        // compté quand même), tour 4 abandonné par un Active Reset puis relancé, tour 5 ;
        // le tour de rentrée n'est jamais bouclé (arrêt avant la ligne).
        assert_eq!(sim.reset_times.len(), 1);
        assert_eq!(laps.len(), 4, "{got:?} attendu {expected:?}");
        assert_eq!(expected.len(), 4);
        for (l, e) in laps.iter().zip(&expected) {
            assert_eq!(l.kind, LapKind::Flying, "{got:?}");
            assert!(l.valid);
            assert!((l.lap_time_ms as f64 - e).abs() <= 20.0, "{} ms au lieu de {e} ms", l.lap_time_ms);
            assert_eq!(l.sectors_ms.len(), 3, "secteurs {:?}", l.sectors_ms);
            assert_eq!(l.sectors_ms.iter().sum::<i32>(), l.lap_time_ms);
            assert!(l.lap_time_ms > 60_000 && l.lap_time_ms < 200_000, "{}", l.lap_time_ms);
            let tel = l.telemetry.as_ref().expect("télémétrie");
            assert_eq!(*tel.t.last().unwrap() as i32, l.lap_time_ms);
        }
        assert_eq!(laps.iter().map(|l| l.lap_number).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
        assert_eq!(laps.iter().filter(|l| l.counts()).count(), 4);
        assert!(laps.iter().all(|l| l.session_id == laps[0].session_id), "une seule session");
    }
}
