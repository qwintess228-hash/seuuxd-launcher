use crate::error::AppResult;
use crate::services::fabric;

#[tauri::command]
pub async fn install_fabric(game_version: String, game_dir: String) -> AppResult<String> {
    fabric::install(&game_version, &game_dir).await
}
