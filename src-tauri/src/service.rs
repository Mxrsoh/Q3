//! Fil d'enregistrement : lit la source (AC ou simulateur) à 60 Hz, découpe les tours,
//! les range dans la file d'attente et prévient l'interface.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use q3_core::recorder::{LapRecorder, RecorderConfig};
use q3_core::sim::{DriverModel, SimSource};
use q3_core::{AcSource, FrameSource, GameStatus, LapRecord};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::setups;
use crate::store::{Settings, Store, StoredLap};

#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    /// « assetto-corsa » ou « simulation ».
    pub source: String,
    /// Le jeu (ou le simulateur) envoie des données.
    pub connected: bool,
    /// En piste, session en cours (ni pause ni replay).
    pub live: bool,
    pub car: String,
    pub track: String,
    pub layout: String,
    pub lap_ms: i32,
    pub speed_kmh: f32,
    pub in_pit_lane: bool,
    /// Tours enregistrés depuis le lancement de l'appli.
    pub laps_recorded: u32,
    pub last_lap: Option<StoredLap>,
}

/// Événement lancé par Quick Play : les tours roulés pendant la session lui sont rattachés.
#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
pub struct ActiveEvent {
    pub id: String,
    pub cars: Vec<String>,
    pub track: String,
    pub layout: String,
    pub allowed_tyres_out: i32,
}

pub struct AppState {
    pub store: Store,
    pub settings: Mutex<Settings>,
    pub status: Mutex<Status>,
    pub default_documents_ac: PathBuf,
    pub app_version: String,
    pub active_event: Mutex<Option<ActiveEvent>>,
    pub content: Mutex<Option<q3_core::content::Content>>,
}

impl AppState {
    pub fn documents_ac(&self) -> PathBuf {
        let s = self.settings.lock().unwrap();
        match &s.ac_documents_override {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => self.default_documents_ac.clone(),
        }
    }

    /// Dossier d'installation du jeu : réglage manuel, sinon recherche dans Steam.
    pub fn install_dir(&self) -> Option<PathBuf> {
        let over = self.settings.lock().unwrap().ac_install_override.clone();
        match over {
            Some(p) if !p.trim().is_empty() => Some(PathBuf::from(p)),
            _ => q3_core::content::find_install_dir(&crate::launcher::steam_roots()),
        }
    }
}

fn make_source(s: &Settings) -> Box<dyn FrameSource> {
    if s.simulation {
        Box::new(SimSource::new(DriverModel::a(), 8, s.sim_speed.clamp(1, 32)))
    } else {
        Box::new(AcSource::new())
    }
}

fn store_lap(app: &AppHandle, state: &AppState, lap: LapRecord, source: &str) {
    let simulated = source == "simulation";
    let setup = if simulated { None } else { setups::most_recent(&state.documents_ac(), &lap.car, &lap.track) };
    let telemetry = lap.telemetry.clone();
    let stored = StoredLap {
        setup_name: setup.as_ref().map(|s| s.name.clone()),
        setup_hash: setup.as_ref().map(|s| s.hash.clone()),
        setup_inferred: setup.is_some(),
        has_telemetry: telemetry.is_some(),
        source: source.to_string(),
        app_version: state.app_version.clone(),
        event_id: state
            .active_event
            .lock()
            .unwrap()
            .as_ref()
            .filter(|e| e.cars.contains(&lap.car) && e.track == lap.track && e.layout == lap.layout)
            .map(|e| e.id.clone()),
        lap,
    };
    if let Err(e) = state.store.enqueue(&stored, telemetry.as_ref()) {
        eprintln!("q3: écriture du tour impossible : {e}");
        return;
    }
    {
        let mut st = state.status.lock().unwrap();
        st.laps_recorded += 1;
        st.last_lap = Some(stored.clone());
    }
    let _ = app.emit("lap-recorded", &stored);
}

pub fn spawn(app: AppHandle, state: Arc<AppState>) {
    std::thread::Builder::new()
        .name("q3-recorder".into())
        .spawn(move || run(app, state))
        .expect("fil d'enregistrement");
}

/// Roues hors piste tolérées : règle de l'événement lancé, sinon réglage général.
fn allowed_out(state: &AppState, settings: &Settings) -> i32 {
    state.active_event.lock().unwrap().as_ref().map(|e| e.allowed_tyres_out).filter(|v| *v >= 0).unwrap_or(settings.allowed_tyres_out)
}

fn run(app: AppHandle, state: Arc<AppState>) {
    let mut settings = state.settings.lock().unwrap().clone();
    let mut source = make_source(&settings);
    let mut allowed = allowed_out(&state, &settings);
    let mut rec = LapRecorder::new(RecorderConfig { allowed_tyres_out: allowed, ..Default::default() });
    let mut last_emit = Instant::now();
    let mut was_connected = false;

    loop {
        // Réglages modifiés : on fige le tour en attente et on repart sur la nouvelle source.
        let current = state.settings.lock().unwrap().clone();
        let now_allowed = allowed_out(&state, &current);
        if current.simulation != settings.simulation || current.sim_speed != settings.sim_speed || now_allowed != allowed {
            if let Some(l) = rec.flush() {
                store_lap(&app, &state, l, source.name());
            }
            if current.simulation != settings.simulation || current.sim_speed != settings.sim_speed {
                source = make_source(&current);
            }
            settings = current;
            allowed = now_allowed;
            rec = LapRecorder::new(RecorderConfig { allowed_tyres_out: allowed, ..Default::default() });
        }

        let steps = if settings.simulation { settings.sim_speed.clamp(1, 32) } else { 1 };
        let mut last = None;
        for _ in 0..steps {
            match source.read() {
                Some(f) => {
                    if let Some(l) = rec.feed(&f) {
                        store_lap(&app, &state, l, source.name());
                    }
                    last = Some(f);
                }
                None => break,
            }
        }

        let connected = last.is_some();
        {
            let mut st = state.status.lock().unwrap();
            st.source = source.name().to_string();
            st.connected = connected;
            if let Some(f) = &last {
                st.live = f.status == GameStatus::Live;
                st.car = f.car.clone();
                st.track = f.track.clone();
                st.layout = f.layout.clone();
                st.lap_ms = f.current_time_ms;
                st.speed_kmh = f.speed_kmh;
                st.in_pit_lane = f.is_in_pit_lane;
            } else {
                st.live = false;
            }
        }
        if last_emit.elapsed() > Duration::from_millis(500) {
            last_emit = Instant::now();
            let st = state.status.lock().unwrap().clone();
            let _ = app.emit("recorder-status", &st);
        }

        if !connected {
            // Jeu fermé : on fige ce qui peut l'être et on attend sans consommer de CPU.
            if let Some(l) = rec.flush() {
                store_lap(&app, &state, l, source.name());
            }
            // Fin de la session lancée par Quick Play : l'événement n'est plus actif.
            if was_connected && !settings.simulation {
                *state.active_event.lock().unwrap() = None;
            }
            was_connected = false;
            std::thread::sleep(Duration::from_secs(1));
        } else {
            was_connected = true;
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}
