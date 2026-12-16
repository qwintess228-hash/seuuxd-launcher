use crate::error::{AppError, AppResult};
use crate::models::Settings;
use crate::services::{auth, installer, java, launcher, mojang};
use std::path::Path;

#[tauri::command]
pub async fn launch_game(version_id: String, mut settings: Settings) -> AppResult<String> {
    mojang::require_id(&version_id)?;
    if settings.memory_mb < 512 {
        return Err(AppError::Launch("memory must be at least 512 MB".into()));
    }
    auth::refresh_active_if_needed().await?;
    if settings.java_path.is_none() {
        settings.java_path = Some(java::ensure_java(&version_id, &settings.game_dir).await?);
    }
    let local = Path::new(&settings.game_dir)
        .join("versions").join(&version_id).join(format!("{version_id}.json"));
    let prepared = if local.exists() {
        installer::prepare_local(&version_id, &settings.game_dir).await?
    } else {
        installer::prepare(&version_id, &settings.game_dir).await?
    };
    launcher::spawn(&prepared, &settings)
}
