// Release builds are GUI-only: no console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use n7_core::api;
use n7_core::install::{ExportOptions, ExportResult, SaveFolderInfo};
use n7_core::rules::Evaluation;
use n7_core::validate::ValidationReport;
use n7_core::Profile;
use tauri::{WebviewUrl, WebviewWindowBuilder};

type CmdResult<T> = Result<T, String>;

#[tauri::command]
fn get_model() -> serde_json::Value {
    api::get_model()
}

#[tauri::command]
fn default_profile() -> Profile {
    api::default_profile()
}

#[tauri::command]
fn evaluate(profile: Profile) -> Evaluation {
    api::evaluate(&profile)
}

#[tauri::command]
fn apply_fix(profile: Profile, rule_id: String, fix_index: usize) -> CmdResult<Profile> {
    api::apply_fix(&profile, &rule_id, fix_index).map_err(|e| e.to_string())
}

#[tauri::command]
fn apply_preset(profile: Profile, preset_id: String) -> CmdResult<Profile> {
    api::apply_preset(&profile, &preset_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn validate(profile: Profile) -> ValidationReport {
    api::validate(&profile)
}

#[tauri::command]
fn detect_save_folder() -> SaveFolderInfo {
    api::detect_save_folder()
}

#[tauri::command]
fn export_save(profile: Profile, opts: ExportOptions) -> CmdResult<ExportResult> {
    api::export_save(&profile, opts).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_profile(path: PathBuf) -> CmdResult<Profile> {
    api::load_profile(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_profile(path: PathBuf, profile: Profile) -> CmdResult<()> {
    api::save_profile(&path, &profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn import_face(profile: Profile, path: PathBuf) -> CmdResult<Profile> {
    api::import_face(&profile, &path).map_err(|e| e.to_string())
}

/// Portable mode: keep WebView2 data next to the exe (`<exe_dir>/N7Data/webview`)
/// when that folder can be created and written, so nothing lands in %LOCALAPPDATA%.
#[cfg(windows)]
fn portable_webview_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.join("N7Data").join("webview");
    std::fs::create_dir_all(&dir).ok()?;
    let probe = dir.join(".write-test");
    std::fs::write(&probe, b"ok").ok()?;
    let _ = std::fs::remove_file(&probe);
    Some(dir)
}

mod updater;

#[tauri::command]
async fn check_update() -> Result<updater::UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(updater::check).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<String, String> {
    // On success the app relaunches on the new exe, so this command never returns Ok.
    tauri::async_runtime::spawn_blocking(updater::install).await.map_err(|e| e.to_string())??;
    app.restart()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_model,
            default_profile,
            evaluate,
            apply_fix,
            apply_preset,
            validate,
            detect_save_folder,
            export_save,
            load_profile,
            save_profile,
            import_face,
            check_update,
            install_update,
        ])
        .setup(|app| {
            #[allow(unused_mut)]
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("N7 Training Program")
                .inner_size(1280.0, 860.0)
                .min_inner_size(1024.0, 700.0)
                .center();
            #[cfg(windows)]
            if let Some(dir) = portable_webview_dir() {
                builder = builder.data_directory(dir);
            }
            builder.build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running N7 Training Program");
}
