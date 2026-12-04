//! Application Q3 : commandes exposées à l'interface, icône de la zone de notification,
//! mises à jour automatiques.

mod launcher;
mod service;
mod setups;
mod store;

use std::sync::{Arc, Mutex};

use q3_core::content::Content;
use q3_core::launch::Launch;
use q3_core::track_map::TrackOutline;
use service::{ActiveEvent, AppState, Status};
use setups::LocalSetup;
use store::{Settings, Store, StoredLap};
use tauri::ipc::Response;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State, WindowEvent};

type AppS<'a> = State<'a, Arc<AppState>>;

#[tauri::command]
fn recorder_status(state: AppS) -> Status {
    state.status.lock().unwrap().clone()
}

/// Tours enregistrés mais pas encore envoyés.
#[tauri::command]
fn queue_list(state: AppS) -> Vec<StoredLap> {
    state.store.pending()
}

/// Tours déjà envoyés, conservés en local.
#[tauri::command]
fn archive_list(state: AppS) -> Vec<StoredLap> {
    state.store.archived()
}

/// Télémétrie compressée (gzip) d'un tour local, renvoyée en binaire.
#[tauri::command]
fn lap_telemetry_gz(state: AppS, id: String) -> Result<Response, String> {
    state.store.telemetry_gz(&id).map(Response::new).ok_or_else(|| "Télémétrie introuvable".into())
}

#[tauri::command]
fn queue_mark_synced(state: AppS, id: String) -> Result<(), String> {
    state.store.mark_synced(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn settings_get(state: AppS) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn settings_set(state: AppS, settings: Settings) -> Result<(), String> {
    state.store.save_settings(&settings).map_err(|e| e.to_string())?;
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

#[derive(serde::Serialize)]
struct AcPaths {
    documents: String,
    setups: String,
    exists: bool,
    default_documents: String,
    install: Option<String>,
}

#[tauri::command]
fn ac_paths(state: AppS) -> AcPaths {
    let docs = state.documents_ac();
    let setups = setups::setups_root(&docs);
    AcPaths {
        documents: docs.to_string_lossy().to_string(),
        exists: setups.is_dir(),
        setups: setups.to_string_lossy().to_string(),
        default_documents: state.default_documents_ac.to_string_lossy().to_string(),
        install: state.install_dir().map(|p| p.to_string_lossy().to_string()),
    }
}

#[tauri::command]
fn local_setups(state: AppS, car: Option<String>) -> Vec<LocalSetup> {
    setups::list(&state.documents_ac(), car.as_deref())
}

#[tauri::command]
fn read_setup(state: AppS, path: String) -> Result<String, String> {
    setups::read(&state.documents_ac(), &path)
}

/// Range un setup reçu dans `setups\<voiture>\<circuit>\`.
#[tauri::command]
fn install_setup(state: AppS, car: String, track: String, name: String, content: String) -> Result<String, String> {
    setups::install(&state.documents_ac(), &car, &track, &name, &content)
}

/// Voitures, circuits et météos installés (mis en cache ; `refresh` pour relire le disque).
#[tauri::command]
async fn ac_content(state: AppS<'_>, refresh: bool) -> Result<Content, String> {
    if !refresh {
        if let Some(c) = state.content.lock().unwrap().clone() {
            return Ok(c);
        }
    }
    let dir = state.install_dir().ok_or("Dossier d'Assetto Corsa introuvable : indiquez-le dans Réglages.")?;
    let c = q3_core::content::scan(&dir);
    *state.content.lock().unwrap() = Some(c.clone());
    Ok(c)
}

/// Axe et largeur de piste du circuit installé (ligne d'IA) ; `None` s'il est absent.
#[tauri::command]
async fn track_outline(state: AppS<'_>, track: String, layout: String) -> Result<Option<TrackOutline>, String> {
    let Some(dir) = state.install_dir() else { return Ok(None) };
    tauri::async_runtime::spawn_blocking(move || q3_core::track_map::load(&dir, &track, &layout))
        .await
        .map_err(|e| e.to_string())
}

/// Quick Play : écrit la session de l'événement et démarre le jeu.
#[tauri::command]
async fn quick_play(state: AppS<'_>, event: ActiveEvent, launch: Launch) -> Result<(), String> {
    let dir = state.install_dir().ok_or("Dossier d'Assetto Corsa introuvable : indiquez-le dans Réglages.")?;
    *state.active_event.lock().unwrap() = Some(event);
    let docs = state.documents_ac();
    let res = tauri::async_runtime::spawn_blocking(move || launcher::start(&dir, &docs, &launch))
        .await
        .map_err(|e| e.to_string())?;
    if res.is_err() {
        *state.active_event.lock().unwrap() = None;
    }
    res
}

#[tauri::command]
fn active_event(state: AppS) -> Option<ActiveEvent> {
    state.active_event.lock().unwrap().clone()
}

#[tauri::command]
fn app_version(state: AppS) -> String {
    state.app_version.clone()
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let store = Store::new(data)?;
            let settings = store.load_settings();
            let documents = app.path().document_dir().unwrap_or_default().join("Assetto Corsa");
            let state = Arc::new(AppState {
                store,
                settings: Mutex::new(settings),
                status: Mutex::new(Status::default()),
                default_documents_ac: documents,
                app_version: app.package_info().version.to_string(),
                active_event: Mutex::new(None),
                content: Mutex::new(None),
            });
            app.manage(state.clone());
            service::spawn(app.handle().clone(), state);

            // Zone de notification : l'enregistrement continue fenêtre fermée.
            let open = MenuItem::with_id(app, "open", "Ouvrir Q3", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::with_id("q3")
                .icon(app.default_window_icon().cloned().expect("icône"))
                .tooltip("Q3 : enregistrement actif")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Fermer la fenêtre la cache ; « Quitter » dans la zone de notification arrête Q3.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            recorder_status,
            queue_list,
            archive_list,
            lap_telemetry_gz,
            queue_mark_synced,
            settings_get,
            settings_set,
            ac_paths,
            local_setups,
            read_setup,
            install_setup,
            ac_content,
            track_outline,
            quick_play,
            active_event,
            app_version,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de Q3");
}
