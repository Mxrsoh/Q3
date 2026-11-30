//! Contenu installé dans Assetto Corsa : voitures, circuits (et configurations), météos.
//! Les métadonnées viennent des fichiers `ui_car.json` et `ui_track.json`, souvent écrits à
//! la main par les auteurs de mods : la lecture est volontairement tolérante.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Identité d'un contenu, partagée dans les événements : elle permet à l'autre pilote de
/// savoir quel mod installer s'il ne l'a pas.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ContentInfo {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub url: String,
    /// Contenu d'origine (Kunos), donc présent chez tous les possesseurs du jeu et des DLC.
    pub official: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CarInfo {
    #[serde(flatten)]
    pub info: ContentInfo,
    pub brand: String,
    pub class: String,
    pub skins: Vec<String>,
    /// Puissance et masse annoncées (texte libre de l'auteur, ex. « 500bhp »).
    pub power: String,
    pub weight: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackInfo {
    #[serde(flatten)]
    pub info: ContentInfo,
    /// Configuration (dossier), vide si le circuit n'en a qu'une.
    pub layout: String,
    pub country: String,
    /// Longueur annoncée (texte libre, ex. « 4.1 km »).
    pub length: String,
    pub pitboxes: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Content {
    pub install_dir: String,
    pub cars: Vec<CarInfo>,
    pub tracks: Vec<TrackInfo>,
    pub weathers: Vec<String>,
}

/// Corrige les écarts courants au JSON : BOM, retours à la ligne et tabulations dans les
/// chaînes, virgules finales.
pub fn sanitize_json(raw: &str) -> String {
    let raw = raw.trim_start_matches('\u{feff}');
    let mut out = String::with_capacity(raw.len());
    let mut in_str = false;
    let mut escaped = false;
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            if escaped {
                escaped = false;
                out.push(c);
            } else if c == '\\' {
                escaped = true;
                out.push(c);
            } else if c == '"' {
                in_str = false;
                out.push(c);
            } else if c == '\n' || c == '\r' || c == '\t' {
                out.push(' ');
            } else {
                out.push(c);
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if c == ',' {
            // Virgule suivie seulement d'espaces puis d'une fermeture : supprimée.
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
            out.push(c);
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

fn read_json(path: &Path) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str(&sanitize_json(&text)).ok()
}

fn s(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(x)) => x.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn is_official(id: &str, author: &str) -> bool {
    id.starts_with("ks_") || author.to_lowercase().contains("kunos")
}

/// Voitures de base du jeu sans préfixe « ks_ ».
const BASE_CARS: &[&str] = &[
    "abarth500", "abarth500_s1", "bmw_1m", "bmw_1m_s3", "bmw_m3_e30", "bmw_m3_e30_drift", "bmw_m3_e30_dtm",
    "bmw_m3_e30_gra", "bmw_m3_e30_s1", "bmw_m3_e92", "bmw_m3_e92_drift", "bmw_m3_e92_s1", "bmw_m3_gt2",
    "bmw_z4", "bmw_z4_drift", "bmw_z4_gt3", "bmw_z4_s1", "ferrari_312t", "ferrari_458", "ferrari_458_gt2",
    "ferrari_458_s3", "ferrari_599xxevo", "ferrari_f40", "ferrari_f40_s3", "ferrari_laferrari", "ktm_xbow_r",
    "lotus_2_eleven", "lotus_2_eleven_gt4", "lotus_49", "lotus_98t", "lotus_elise_sc", "lotus_elise_sc_s1",
    "lotus_elise_sc_s2", "lotus_evora_gtc", "lotus_evora_gte", "lotus_evora_gte_carbon", "lotus_evora_gx",
    "lotus_evora_s", "lotus_evora_s_s2", "lotus_exige_240", "lotus_exige_240_s3", "lotus_exige_s",
    "lotus_exige_s_roadster", "lotus_exige_scura", "lotus_exige_v6_cup", "lotus_exos_125", "lotus_exos_125_s1",
    "mclaren_mp412c", "mclaren_mp412c_gt3", "mercedes_sls", "mercedes_sls_gt3", "p4-5_2011", "pagani_huayra",
    "pagani_zonda_r", "ruf_yellowbird", "shelby_cobra_427sc", "tatuusfa1",
];
const BASE_TRACKS: &[&str] = &["drift", "imola", "magione", "monza", "monza66", "mugello", "spa", "trento-bondone"];

fn car_info(dir: &Path) -> Option<CarInfo> {
    let id = dir.file_name()?.to_string_lossy().to_string();
    if !dir.join("data.acd").exists() && !dir.join("data").is_dir() {
        return None;
    }
    let ui = read_json(&dir.join("ui").join("ui_car.json")).unwrap_or(Value::Null);
    let author = s(&ui, "author");
    let mut skins: Vec<String> = fs::read_dir(dir.join("skins"))
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    skins.sort();
    let specs = ui.get("specs").cloned().unwrap_or(Value::Null);
    let name = s(&ui, "name");
    Some(CarInfo {
        info: ContentInfo {
            name: if name.is_empty() { id.clone() } else { name },
            official: is_official(&id, &author) || BASE_CARS.contains(&id.as_str()),
            author,
            version: s(&ui, "version"),
            url: s(&ui, "url"),
            id,
        },
        brand: s(&ui, "brand"),
        class: s(&ui, "class"),
        skins,
        power: s(&specs, "bhp"),
        weight: s(&specs, "weight"),
    })
}

fn track_info(id: &str, layout: &str, ui: &Value) -> TrackInfo {
    let author = s(ui, "author");
    let name = s(ui, "name");
    TrackInfo {
        info: ContentInfo {
            id: id.to_string(),
            name: if name.is_empty() { format!("{id} {layout}").trim().to_string() } else { name },
            official: is_official(id, &author) || BASE_TRACKS.contains(&id),
            author,
            version: s(ui, "version"),
            url: s(ui, "url"),
        },
        layout: layout.to_string(),
        country: s(ui, "country"),
        length: s(ui, "length"),
        pitboxes: s(ui, "pitboxes"),
    }
}

/// Configurations d'un circuit : `ui/ui_track.json` (une seule) ou `ui/<config>/ui_track.json`.
fn tracks_of(dir: &Path) -> Vec<TrackInfo> {
    let Some(id) = dir.file_name().map(|n| n.to_string_lossy().to_string()) else { return vec![] };
    let ui_dir = dir.join("ui");
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&ui_dir) {
        for e in rd.flatten().filter(|e| e.path().is_dir()) {
            let layout = e.file_name().to_string_lossy().to_string();
            // Une configuration a aussi son dossier de données à la racine du circuit.
            if !dir.join(&layout).is_dir() {
                continue;
            }
            if let Some(ui) = read_json(&e.path().join("ui_track.json")) {
                out.push(track_info(&id, &layout, &ui));
            }
        }
    }
    if out.is_empty() {
        if let Some(ui) = read_json(&ui_dir.join("ui_track.json")) {
            out.push(track_info(&id, "", &ui));
        } else if dir.join("data").is_dir() || dir.join("models.ini").exists() {
            out.push(track_info(&id, "", &Value::Null));
        }
    }
    out.sort_by(|a, b| a.layout.cmp(&b.layout));
    out
}

pub fn scan(install_dir: &Path) -> Content {
    let content = install_dir.join("content");
    let mut cars: Vec<CarInfo> = fs::read_dir(content.join("cars"))
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| car_info(&e.path())).collect())
        .unwrap_or_default();
    cars.sort_by_key(|a| a.info.name.to_lowercase());
    let mut tracks: Vec<TrackInfo> = fs::read_dir(content.join("tracks"))
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).flat_map(|e| tracks_of(&e.path())).collect())
        .unwrap_or_default();
    tracks.sort_by_key(|a| a.info.name.to_lowercase());
    let mut weathers: Vec<String> = fs::read_dir(content.join("weather"))
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    weathers.sort();
    Content { install_dir: install_dir.to_string_lossy().to_string(), cars, tracks, weathers }
}

/// Bibliothèques Steam listées dans `libraryfolders.vdf`.
pub fn parse_library_folders(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|l| {
            let t = l.trim();
            let rest = t.strip_prefix("\"path\"")?.trim();
            let p = rest.trim_matches('"').replace("\\\\", "\\");
            if p.is_empty() { None } else { Some(PathBuf::from(p)) }
        })
        .collect()
}

/// Dossier d'installation d'AC : celui qui contient `acs.exe`.
pub fn find_install_dir(steam_roots: &[PathBuf]) -> Option<PathBuf> {
    let mut libs: Vec<PathBuf> = Vec::new();
    for root in steam_roots {
        libs.push(root.clone());
        if let Ok(vdf) = fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
            libs.extend(parse_library_folders(&vdf));
        }
    }
    libs.into_iter()
        .map(|l| l.join("steamapps").join("common").join("assettocorsa"))
        .find(|p| p.join("acs.exe").exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_handles_mod_files() {
        let raw = "\u{feff}{\n \"name\": \"Super\tCar\",\n \"tags\": [\"a\", \"b\",],\n \"url\": \"https://x\",\n}";
        let v: Value = serde_json::from_str(&sanitize_json(raw)).unwrap();
        assert_eq!(v["name"], "Super Car");
        assert_eq!(v["tags"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn vdf_paths() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
        let p = parse_library_folders(vdf);
        assert_eq!(p, vec![PathBuf::from("C:\\Program Files (x86)\\Steam"), PathBuf::from("D:\\SteamLibrary")]);
    }

    #[test]
    fn scan_fake_install() {
        let root = std::env::temp_dir().join(format!("q3-ac-{}", uuid::Uuid::new_v4()));
        let car = root.join("content/cars/mod_car_x");
        fs::create_dir_all(car.join("ui")).unwrap();
        fs::create_dir_all(car.join("skins/red")).unwrap();
        fs::write(car.join("data.acd"), b"").unwrap();
        fs::write(car.join("ui/ui_car.json"), "{\"name\":\"Mod Car X\",\"brand\":\"X\",\"author\":\"Team X\",\"version\":\"1.2\",\"url\":\"https://example.org\",\"specs\":{\"bhp\":\"500bhp\"},}").unwrap();
        let tr = root.join("content/tracks/ks_vallelunga");
        for l in ["club_circuit", "extended_circuit"] {
            fs::create_dir_all(tr.join(l)).unwrap();
            fs::create_dir_all(tr.join("ui").join(l)).unwrap();
            fs::write(tr.join("ui").join(l).join("ui_track.json"), format!("{{\"name\":\"Vallelunga {l}\",\"length\":\"4085\"}}")).unwrap();
        }
        fs::create_dir_all(root.join("content/weather/3_clear")).unwrap();
        let c = scan(&root);
        assert_eq!(c.cars.len(), 1);
        assert_eq!(c.cars[0].info.name, "Mod Car X");
        assert!(!c.cars[0].info.official);
        assert_eq!(c.cars[0].skins, vec!["red".to_string()]);
        assert_eq!(c.tracks.len(), 2);
        assert!(c.tracks.iter().all(|t| t.info.official));
        assert_eq!(c.weathers, vec!["3_clear".to_string()]);
        fs::remove_dir_all(root).ok();
    }
}
