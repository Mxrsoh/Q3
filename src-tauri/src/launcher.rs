//! Quick Play : prépare la session de l'événement et démarre Assetto Corsa.
//!
//! Méthode « AppID » (celle de Content Manager) : `steam_appid.txt` dans le dossier du jeu
//! permet de démarrer `acs.exe` directement, Steam étant lancé. Le jeu lit alors
//! `Documents\Assetto Corsa\cfg\race.ini` et `assists.ini`, écrits juste avant.

use std::path::{Path, PathBuf};

use q3_core::launch::{assists_ini, race_ini, Launch};

/// Identifiant Steam d'Assetto Corsa.
#[cfg_attr(not(windows), allow(dead_code))]
pub const AC_APP_ID: &str = "244210";

/// Écrit les fichiers de la session (testable hors Windows).
pub fn write_session_files(documents_ac: &Path, launch: &Launch) -> Result<PathBuf, String> {
    let cfg = documents_ac.join("cfg");
    std::fs::create_dir_all(&cfg).map_err(|e| format!("Dossier cfg inaccessible : {e}"))?;
    let race = cfg.join("race.ini");
    // Sauvegarde unique de la configuration précédente du pilote.
    for name in ["race.ini", "assists.ini"] {
        let p = cfg.join(name);
        let bak = cfg.join(format!("{name}.avant-q3"));
        if p.exists() && !bak.exists() {
            let _ = std::fs::copy(&p, &bak);
        }
    }
    std::fs::write(&race, race_ini(launch)).map_err(|e| format!("Écriture de race.ini impossible : {e}"))?;
    std::fs::write(cfg.join("assists.ini"), assists_ini(&launch.conditions)).map_err(|e| format!("Écriture de assists.ini impossible : {e}"))?;
    Ok(race)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::time::{Duration, Instant};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn running(exe: &str) -> bool {
        Command::new("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {exe}"), "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&exe.to_lowercase()))
            .unwrap_or(false)
    }

    /// Dossiers Steam candidats : registre, puis emplacements par défaut.
    pub fn steam_roots() -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Ok(o) = Command::new("reg")
            .args(["query", "HKCU\\Software\\Valve\\Steam", "/v", "SteamPath"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let out = String::from_utf8_lossy(&o.stdout);
            if let Some(line) = out.lines().find(|l| l.contains("SteamPath")) {
                if let Some(idx) = line.find("REG_SZ") {
                    let p = line[idx + 6..].trim().replace('/', "\\");
                    if !p.is_empty() {
                        roots.push(PathBuf::from(p));
                    }
                }
            }
        }
        roots.push(PathBuf::from("C:\\Program Files (x86)\\Steam"));
        roots.push(PathBuf::from("C:\\Program Files\\Steam"));
        roots
    }

    pub fn start(install_dir: &Path, documents_ac: &Path, launch: &Launch) -> Result<(), String> {
        let acs = install_dir.join("acs.exe");
        if !acs.exists() {
            return Err(format!("acs.exe introuvable dans {}", install_dir.display()));
        }
        if running("acs.exe") {
            return Err("Assetto Corsa est déjà en cours : quittez la session actuelle, puis relancez.".into());
        }
        write_session_files(documents_ac, launch)?;

        let appid = install_dir.join("steam_appid.txt");
        if !appid.exists() {
            std::fs::write(&appid, AC_APP_ID).map_err(|e| format!("Écriture de steam_appid.txt impossible : {e}"))?;
        }

        if !running("steam.exe") {
            Command::new("cmd")
                .args(["/C", "start", "", "steam://open/main"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("Démarrage de Steam impossible : {e}"))?;
            let t0 = Instant::now();
            while !running("steam.exe") {
                if t0.elapsed() > Duration::from_secs(60) {
                    return Err("Steam ne démarre pas : lancez-le puis réessayez.".into());
                }
                std::thread::sleep(Duration::from_secs(1));
            }
            // Laisse à Steam le temps d'ouvrir la session de l'utilisateur.
            std::thread::sleep(Duration::from_secs(8));
        }

        Command::new(&acs)
            .current_dir(install_dir)
            .spawn()
            .map_err(|e| format!("Lancement de acs.exe impossible : {e}"))?;
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn steam_roots() -> Vec<PathBuf> {
        Vec::new()
    }

    pub fn start(_install_dir: &Path, documents_ac: &Path, launch: &Launch) -> Result<(), String> {
        write_session_files(documents_ac, launch)?;
        Err("Fichiers de session écrits ; le lancement d'Assetto Corsa n'est possible que sous Windows.".into())
    }
}

pub use imp::{start, steam_roots};

#[cfg(test)]
mod tests {
    use super::*;
    use q3_core::launch::Conditions;

    #[test]
    fn writes_and_backs_up() {
        let docs = std::env::temp_dir().join(format!("q3-docs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(docs.join("cfg")).unwrap();
        std::fs::write(docs.join("cfg/race.ini"), "ancien").unwrap();
        let l = Launch { car: "c".into(), skin: "s".into(), track: "t".into(), layout: "".into(), driver_name: "M".into(), conditions: Conditions::default() };
        write_session_files(&docs, &l).unwrap();
        assert_eq!(std::fs::read_to_string(docs.join("cfg/race.ini.avant-q3")).unwrap(), "ancien");
        assert!(std::fs::read_to_string(docs.join("cfg/race.ini")).unwrap().contains("MODEL=c"));
        assert!(std::fs::read_to_string(docs.join("cfg/assists.ini")).unwrap().starts_with("[ASSISTS]"));
        std::fs::remove_dir_all(docs).ok();
    }
}
