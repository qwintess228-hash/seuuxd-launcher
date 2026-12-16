use crate::error::AppResult;
use crate::services::quilt;

#[tauri::command]
pub async fn install_quilt(game_version: String, game_dir: String) -> AppResult<String> {
    quilt::install_quilt(&game_version, &game_dir).await
}
