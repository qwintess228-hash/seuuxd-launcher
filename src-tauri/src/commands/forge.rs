use crate::error::AppResult;
use crate::services::forge;

#[tauri::command]
pub async fn install_forge(game_version: String, game_dir: String) -> AppResult<String> {
    forge::install_forge(&game_version, &game_dir).await
}

#[tauri::command]
pub async fn install_neoforge(game_version: String, game_dir: String) -> AppResult<String> {
    forge::install_neoforge(&game_version, &game_dir).await
}
