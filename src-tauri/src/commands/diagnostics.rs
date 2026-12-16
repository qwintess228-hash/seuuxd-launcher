#[tauri::command]
pub fn diagnose_crash(log: String) -> Vec<String> {
    crate::services::diagnostics::analyze(&log)
}
