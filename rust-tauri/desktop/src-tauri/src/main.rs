#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use filmmeta_core::{catalog, read_photo, FieldDefinition, MetadataSnapshot, VERSION};
use serde::Serialize;
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
struct Bootstrap { version: &'static str, fields: &'static [FieldDefinition] }

#[tauri::command]
fn bootstrap() -> Bootstrap { Bootstrap { version: VERSION, fields: catalog() } }

#[tauri::command]
async fn choose_files(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file()
            .add_filter("JPEG, TIFF, DNG", &["jpg", "jpeg", "tif", "tiff", "dng"])
            .blocking_pick_files().unwrap_or_default().into_iter()
            .map(|file| file.into_path().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string()))
            .collect()
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn read_image(path: String) -> Result<MetadataSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || read_photo(std::path::Path::new(&path)).map_err(|e| e.to_string()))
        .await.map_err(|e| e.to_string())?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![bootstrap, choose_files, read_image])
        .run(tauri::generate_context!())
        .expect("FilmMeta could not start");
}
