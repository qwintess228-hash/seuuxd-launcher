use crate::error::AppResult;
use crate::services::ely::{self, ElyAccountInfo};

#[tauri::command]
pub async fn login_ely(username: String, password: String) -> AppResult<ElyAccountInfo> {
    ely::login(&username, &password).await
}

#[tauri::command]
pub fn list_ely_accounts() -> Vec<ElyAccountInfo> { ely::list() }

#[tauri::command]
pub fn set_active_ely(id: String) -> AppResult<()> { ely::set_active(&id) }

#[tauri::command]
pub fn remove_ely(id: String) -> AppResult<()> { ely::remove(&id) }
