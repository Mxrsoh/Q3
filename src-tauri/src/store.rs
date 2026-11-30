//! Stockage local : file d'attente des tours à synchroniser, archive des tours déjà
//! envoyés, réglages. Tout est en fichiers JSON dans le dossier de données de l'appli.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use q3_core::{LapRecord, Telemetry};
use serde::{Deserialize, Serialize};

/// Tour tel qu'il est stocké et envoyé : l'enregistrement du cœur, plus le setup déduit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredLap {
    #[serde(flatten)]
    pub lap: LapRecord,
    pub setup_name: Option<String>,
    pub setup_hash: Option<String>,
    /// Vrai si le setup a été déduit (dernier fichier enregistré), et non imposé par Q3.
    pub setup_inferred: bool,
    pub has_telemetry: bool,
    pub source: String,
    pub app_version: String,
    /// Événement lancé par Quick Play pendant lequel le tour a été roulé.
    #[serde(default)]
    pub event_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Source simulée au lieu d'Assetto Corsa (tests sans le jeu).
    pub simulation: bool,
    /// Accélération du simulateur (1 = temps réel).
    pub sim_speed: u32,
    /// Roues hors piste tolérées avant de déclarer une coupe.
    pub allowed_tyres_out: i32,
    /// Dossier « Documents\Assetto Corsa » s'il n'est pas à l'emplacement standard.
    pub ac_documents_override: Option<String>,
    /// Dossier d'installation du jeu (celui de acs.exe) s'il n'est pas détecté.
    pub ac_install_override: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { simulation: false, sim_speed: 8, allowed_tyres_out: 2, ac_documents_override: None, ac_install_override: None }
    }
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(root.join("queue"))?;
        fs::create_dir_all(root.join("archive"))?;
        Ok(Self { root })
    }

    fn queue(&self) -> PathBuf {
        self.root.join("queue")
    }

    fn archive(&self) -> PathBuf {
        self.root.join("archive")
    }

    fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn load_settings(&self) -> Settings {
        fs::read_to_string(self.settings_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> std::io::Result<()> {
        write_atomic(&self.settings_path(), serde_json::to_string_pretty(s)?.as_bytes())
    }

    /// Écrit un tour (et sa télémétrie compressée) dans la file d'attente.
    pub fn enqueue(&self, lap: &StoredLap, telemetry: Option<&Telemetry>) -> std::io::Result<()> {
        let id = lap.lap.id.to_string();
        if let Some(t) = telemetry {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(serde_json::to_string(t)?.as_bytes())?;
            write_atomic(&self.queue().join(format!("{id}.tel.json.gz")), &enc.finish()?)?;
        }
        // Le fichier du tour est écrit en dernier : sa présence garantit celle de la télémétrie.
        write_atomic(&self.queue().join(format!("{id}.json")), serde_json::to_string(lap)?.as_bytes())
    }

    fn list_dir(&self, dir: &Path) -> Vec<StoredLap> {
        let mut out: Vec<StoredLap> = fs::read_dir(dir)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| {
                        let n = e.file_name().to_string_lossy().to_string();
                        n.ends_with(".json") && !n.ends_with(".tel.json")
                    })
                    .filter_map(|e| fs::read_to_string(e.path()).ok())
                    .filter_map(|s| serde_json::from_str(&s).ok())
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by_key(|l| l.lap.recorded_at);
        out
    }

    pub fn pending(&self) -> Vec<StoredLap> {
        self.list_dir(&self.queue())
    }

    pub fn archived(&self) -> Vec<StoredLap> {
        self.list_dir(&self.archive())
    }

    /// Télémétrie compressée d'un tour, qu'il soit en attente ou archivé.
    pub fn telemetry_gz(&self, id: &str) -> Option<Vec<u8>> {
        valid_id(id)?;
        let name = format!("{id}.tel.json.gz");
        fs::read(self.queue().join(&name)).or_else(|_| fs::read(self.archive().join(&name))).ok()
    }

    /// Télémétrie décodée (utilisée par les tests et l'export).
    #[allow(dead_code)]
    pub fn telemetry(&self, id: &str) -> Option<Telemetry> {
        let gz = self.telemetry_gz(id)?;
        let mut s = String::new();
        GzDecoder::new(&gz[..]).read_to_string(&mut s).ok()?;
        serde_json::from_str(&s).ok()
    }

    /// Déplace un tour synchronisé de la file vers l'archive.
    pub fn mark_synced(&self, id: &str) -> std::io::Result<()> {
        if valid_id(id).is_none() {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "identifiant invalide"));
        }
        for name in [format!("{id}.tel.json.gz"), format!("{id}.json")] {
            let from = self.queue().join(&name);
            if from.exists() {
                fs::rename(&from, self.archive().join(&name))?;
            }
        }
        Ok(())
    }
}

/// N'accepte que des UUID : aucun chemin ne peut être fabriqué depuis l'interface.
fn valid_id(id: &str) -> Option<()> {
    uuid::Uuid::parse_str(id).ok().map(|_| ())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use q3_core::recorder::{LapRecorder, RecorderConfig};
    use q3_core::sim::{DriverModel, SimSession};

    #[test]
    fn queue_roundtrip() {
        let dir = std::env::temp_dir().join(format!("q3-test-{}", uuid::Uuid::new_v4()));
        let store = Store::new(dir.clone()).unwrap();
        let mut sim = SimSession::new(DriverModel::a(), 3);
        let mut rec = LapRecorder::new(RecorderConfig::default());
        let mut laps = Vec::new();
        while !sim.finished() {
            if let Some(l) = rec.feed(&sim.step()) {
                laps.push(l);
            }
        }
        let flying = laps.into_iter().find(|l| l.counts()).unwrap();
        let tel = flying.telemetry.clone();
        let stored = StoredLap {
            lap: flying,
            setup_name: Some("Marceau_v1".into()),
            setup_hash: None,
            setup_inferred: true,
            has_telemetry: tel.is_some(),
            source: "simulation".into(),
            app_version: "0.1.0".into(),
            event_id: None,
        };
        store.enqueue(&stored, tel.as_ref()).unwrap();
        let id = stored.lap.id.to_string();
        assert_eq!(store.pending().len(), 1);
        assert_eq!(store.telemetry(&id).unwrap(), tel.unwrap());
        store.mark_synced(&id).unwrap();
        assert!(store.pending().is_empty());
        assert_eq!(store.archived().len(), 1);
        assert!(store.telemetry_gz(&id).is_some());
        assert!(store.telemetry_gz("../../etc/passwd").is_none());
        fs::remove_dir_all(dir).ok();
    }
}
