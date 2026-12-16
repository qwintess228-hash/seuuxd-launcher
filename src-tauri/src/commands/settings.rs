use crate::error::AppResult;
use crate::models::Settings;
use std::fs;
use std::path::PathBuf;

fn settings_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("seuuxd-launcher").join("settings.json")
}

#[tauri::command]
pub fn get_settings() -> AppResult<Settings> {
    let path = settings_path();
    if !path.exists() { return Ok(Settings::default()); }
    let data = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&data).unwrap_or_default())
}

#[tauri::command]
pub fn save_settings(settings: Settings) -> AppResult<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
    fs::write(path, serde_json::to_string_pretty(&settings)?)?;
    Ok(())
}

#[tauri::command]
pub fn detect_java() -> Option<String> {
    crate::services::java::detect()
}
