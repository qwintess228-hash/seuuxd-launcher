use crate::error::{AppError, AppResult};
use crate::models::{InstalledMod, ModHit};
use crate::services::{curseforge, modrinth};

#[tauri::command]
pub async fn search_content(
    source: String, query: String, game_version: String, loader: String, kind: String,
) -> AppResult<Vec<ModHit>> {
    if source == "curseforge" {
        curseforge::search(&query, &game_version, &loader, &kind).await
    } else {
        modrinth::search(&query, &game_version, &loader, &kind).await
    }
}

#[tauri::command]
pub async fn install_content(
    source: String, project_id: String, game_version: String,
    loader: String, game_dir: String, kind: String,
) -> AppResult<Vec<String>> {
    if source == "curseforge" {
        let mod_id = project_id.parse::<u64>()
            .map_err(|_| AppError::NotFound("invalid CurseForge mod id".into()))?;
        curseforge::install(mod_id, &game_version, &loader, &game_dir, &kind).await
    } else {
        modrinth::install(&project_id, &game_version, &loader, &game_dir, &kind).await
    }
}

#[tauri::command]
pub fn list_content(source: String, game_dir: String, kind: String) -> AppResult<Vec<InstalledMod>> {
    if source == "curseforge" {
        curseforge::list(&game_dir, &kind)
    } else {
        modrinth::list(&game_dir, &kind)
    }
}

#[tauri::command]
pub fn toggle_content(source: String, game_dir: String, kind: String, filename: String, enabled: bool) -> AppResult<()> {
    if source == "curseforge" {
        curseforge::toggle(&game_dir, &kind, &filename, enabled)
    } else {
        modrinth::toggle(&game_dir, &kind, &filename, enabled)
    }
}

#[tauri::command]
pub fn remove_content(source: String, game_dir: String, kind: String, filename: String) -> AppResult<()> {
    if source == "curseforge" {
        curseforge::remove(&game_dir, &kind, &filename)
    } else {
        modrinth::remove(&game_dir, &kind, &filename)
    }
}


#[tauri::command]
pub async fn update_mods(game_dir: String, game_version: String, loader: String) -> AppResult<Vec<String>> {
    modrinth::update_mods(&game_dir, &game_version, &loader).await
}
