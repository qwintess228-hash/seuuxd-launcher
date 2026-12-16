use crate::error::AppResult;
use crate::services::auth::{self, AccountStoreInfo, DeviceCodeInfo, PollResult};

#[tauri::command]
pub async fn begin_microsoft_login() -> AppResult<DeviceCodeInfo> {
    auth::begin_login().await
}

#[tauri::command]
pub async fn poll_microsoft_login(device_code: String) -> AppResult<PollResult> {
    auth::poll_login(&device_code).await
}

#[tauri::command]
pub fn list_accounts() -> AccountStoreInfo {
    auth::list_accounts()
}

#[tauri::command]
pub fn set_active_account(id: String) -> AppResult<()> {
    auth::set_active(&id)
}

#[tauri::command]
pub fn remove_account(id: String) -> AppResult<()> {
    auth::remove(&id)
}


#[tauri::command]
pub fn use_offline_account(name: String) -> AppResult<()> {
    auth::set_offline(&name)
}
