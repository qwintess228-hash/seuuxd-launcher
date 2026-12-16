use crate::error::AppResult;
use crate::services::{fabric, forge, installer, modpack, quilt};
use crate::services::modpack::{ExportResult, ImportResult};

#[tauri::command]
pub fn export_modpack(
    game_dir: String,
    output: Option<String>,
    name: String,
    game_version: String,
    loader: String,
) -> AppResult<ExportResult> {
    modpack::export(&game_dir, output, &name, &game_version, &loader)
}

#[tauri::command]
pub async fn import_modpack(path: String, game_dir: String) -> AppResult<ImportResult> {
    let mut result = modpack::import(&path, &game_dir)?;
    if result.game_version.trim().is_empty() {
        result.install_error = Some("в сборке не указана версия игры".into());
        return Ok(result);
    }

    let installed = match result.loader.to_ascii_lowercase().as_str() {
        "fabric" => fabric::install(&result.game_version, &game_dir).await,
        "quilt" => quilt::install_quilt(&result.game_version, &game_dir).await,
        "forge" => forge::install_forge(&result.game_version, &game_dir).await,
        "neoforge" => forge::install_neoforge(&result.game_version, &game_dir).await,
        "vanilla" | "minecraft" | "" => {
            installer::prepare(&result.game_version, &game_dir).await.map(|_| result.game_version.clone())
        }
        other => Err(crate::error::AppError::NotFound(format!("unsupported loader: {other}"))),
    };

    match installed {
        Ok(id) => result.version_id = Some(id),
        Err(e) => result.install_error = Some(e.to_string()),
    }
    Ok(result)
}
