use crate::error::AppResult;
use crate::models::Version;
use crate::services::mojang;
use std::path::Path;

#[tauri::command]
pub async fn get_versions() -> AppResult<Vec<Version>> {
    mojang::fetch_versions().await
}

#[tauri::command]
pub fn get_local_versions(game_dir: String) -> Vec<Version> {
    let dir = Path::new(&game_dir).join("versions");
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return out; };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() { continue; }
        let id = entry.file_name().to_string_lossy().to_string();
        if !path.join(format!("{id}.json")).exists() { continue; }
        let kind = if id.starts_with("fabric-loader-") { "fabric" }
            else if id.starts_with("quilt-loader-") { "quilt" }
            else if id.starts_with("forge-") { "forge" }
            else if id.starts_with("neoforge-") { "neoforge" }
            else { "release" };
        out.push(Version { id, kind: kind.into(), release_time: String::new(), url: String::new() });
    }
    out
}
