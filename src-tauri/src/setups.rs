//! Dossier des setups d'Assetto Corsa : `Documents\Assetto Corsa\setups\<voiture>\<circuit>\`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use q3_core::setup::{safe_file_name, setup_hash};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct LocalSetup {
    pub car: String,
    pub track: String,
    pub name: String,
    pub path: String,
    /// Date de dernière modification (secondes depuis 1970).
    pub modified: u64,
    pub hash: String,
}

pub fn setups_root(documents_ac: &Path) -> PathBuf {
    documents_ac.join("setups")
}

fn modified_secs(p: &Path) -> u64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Liste les setups `.ini`, éventuellement pour une seule voiture.
pub fn list(documents_ac: &Path, car: Option<&str>) -> Vec<LocalSetup> {
    let root = setups_root(documents_ac);
    let mut out = Vec::new();
    let Ok(cars) = fs::read_dir(&root) else { return out };
    for c in cars.flatten().filter(|e| e.path().is_dir()) {
        let car_id = c.file_name().to_string_lossy().to_string();
        if car.is_some_and(|w| w != car_id) {
            continue;
        }
        let Ok(tracks) = fs::read_dir(c.path()) else { continue };
        for t in tracks.flatten().filter(|e| e.path().is_dir()) {
            let track_id = t.file_name().to_string_lossy().to_string();
            let Ok(files) = fs::read_dir(t.path()) else { continue };
            for f in files.flatten() {
                let p = f.path();
                if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("ini")) != Some(true) {
                    continue;
                }
                let Ok(content) = fs::read_to_string(&p) else { continue };
                out.push(LocalSetup {
                    car: car_id.clone(),
                    track: track_id.clone(),
                    name: p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                    path: p.to_string_lossy().to_string(),
                    modified: modified_secs(&p),
                    hash: setup_hash(&content),
                });
            }
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.modified));
    out
}

/// Setup le plus récemment enregistré pour la voiture et le circuit (ou « generic ») :
/// c'est le plus probablement celui en cours d'utilisation.
pub fn most_recent(documents_ac: &Path, car: &str, track: &str) -> Option<LocalSetup> {
    list(documents_ac, Some(car)).into_iter().find(|s| s.track == track || s.track == "generic")
}

/// Lit un setup, uniquement s'il se trouve dans le dossier des setups.
pub fn read(documents_ac: &Path, path: &str) -> Result<String, String> {
    let root = fs::canonicalize(setups_root(documents_ac)).map_err(|_| "Dossier des setups introuvable".to_string())?;
    let p = fs::canonicalize(path).map_err(|_| "Fichier introuvable".to_string())?;
    if !p.starts_with(&root) {
        return Err("Chemin hors du dossier des setups".into());
    }
    fs::read_to_string(p).map_err(|e| e.to_string())
}

/// Installe un setup reçu dans le bon dossier ; ne remplace jamais un fichier existant
/// différent (un suffixe est ajouté).
pub fn install(documents_ac: &Path, car: &str, track: &str, file_stem: &str, content: &str) -> Result<String, String> {
    let car = safe_file_name(car);
    let track = safe_file_name(track);
    let dir = setups_root(documents_ac).join(&car).join(&track);
    fs::create_dir_all(&dir).map_err(|e| format!("Création du dossier impossible : {e}"))?;
    let stem = safe_file_name(file_stem);
    let wanted = setup_hash(content);
    for i in 0..100 {
        let name = if i == 0 { format!("{stem}.ini") } else { format!("{stem} ({i}).ini") };
        let p = dir.join(&name);
        match fs::read_to_string(&p) {
            Ok(existing) if setup_hash(&existing) == wanted => return Ok(p.to_string_lossy().to_string()),
            Ok(_) => continue,
            Err(_) => {
                fs::write(&p, content.replace("\r\n", "\n").replace('\n', "\r\n")).map_err(|e| e.to_string())?;
                return Ok(p.to_string_lossy().to_string());
            }
        }
    }
    Err("Trop de fichiers du même nom".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_then_list() {
        let docs = std::env::temp_dir().join(format!("q3-ac-{}", uuid::Uuid::new_v4()));
        let p1 = install(&docs, "ks_porsche_911_gt3_r_2016", "q3_demo", "Ami_v2", "[FUEL]\nVALUE=30\n").unwrap();
        // Même contenu : même fichier, pas de doublon.
        let p2 = install(&docs, "ks_porsche_911_gt3_r_2016", "q3_demo", "Ami_v2", "[FUEL]\r\nVALUE=30\r\n").unwrap();
        assert_eq!(p1, p2);
        // Contenu différent : suffixe.
        let p3 = install(&docs, "ks_porsche_911_gt3_r_2016", "q3_demo", "Ami_v2", "[FUEL]\nVALUE=40\n").unwrap();
        assert!(p3.ends_with("Ami_v2 (1).ini"));
        let l = list(&docs, None);
        assert_eq!(l.len(), 2);
        assert!(read(&docs, &p1).unwrap().contains("VALUE=30"));
        assert!(read(&docs, "/etc/hostname").is_err());
        assert!(most_recent(&docs, "ks_porsche_911_gt3_r_2016", "q3_demo").is_some());
        fs::remove_dir_all(docs).ok();
    }
}
