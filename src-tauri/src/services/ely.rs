use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const AUTH: &str = "https://authserver.ely.by/auth";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElyAccountInfo {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ElyStored {
    id: String,
    username: String,
    uuid: String,
    access_token: String,
    client_token: String,
    skin_url: Option<String>,
    active: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthResponse {
    access_token: String,
    client_token: String,
    selected_profile: Option<Profile>,
}

#[derive(Deserialize)]
struct Profile { id: String, name: String }

#[derive(Deserialize)]
struct ProfileResponse {
    id: String,
    name: String,
    skins: Option<Vec<Skin>>,
}

#[derive(Deserialize)]
struct Skin { url: String }

fn path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from("."))
        .join("seuuxd-launcher").join("ely.json")
}

fn load() -> Vec<ElyStored> {
    std::fs::read_to_string(path()).ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(accounts: &[ElyStored]) -> AppResult<()> {
    let path = path();
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(&path, serde_json::to_string_pretty(accounts)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn info(a: &ElyStored) -> ElyAccountInfo {
    ElyAccountInfo { id: a.id.clone(), username: a.username.clone(), uuid: a.uuid.clone(), skin_url: a.skin_url.clone(), active: a.active }
}

pub fn list() -> Vec<ElyAccountInfo> { load().iter().map(info).collect() }

pub async fn login(username: &str, password: &str) -> AppResult<ElyAccountInfo> {
    let client = reqwest::Client::builder().user_agent("seuuxd-launcher/0.1.0")
        .build().map_err(|e| AppError::Network(e.to_string()))?;
    let auth: AuthResponse = client.post(format!("{AUTH}/authenticate"))
        .json(&serde_json::json!({
            "username": username,
            "password": password,
            "clientToken": uuid::Uuid::new_v4().to_string(),
            "requestUser": true
        }))
        .send().await?
        .error_for_status()?
        .json().await?;

    let profile = auth.selected_profile.ok_or_else(|| AppError::Network("Ely.by profile not found".into()))?;
    let profile_info: ProfileResponse = client
        .get(format!("https://authserver.ely.by/api/users/profiles/minecraft/{}", profile.name))
        .send().await.ok()
        .and_then(|r| r.error_for_status().ok())
        .map(|_| ProfileResponse { id: profile.id.clone(), name: profile.name.clone(), skins: None })
        .unwrap_or(ProfileResponse { id: profile.id.clone(), name: profile.name.clone(), skins: None });

    let mut accounts = load();
    for a in accounts.iter_mut() { a.active = false; }
    accounts.retain(|a| a.id != profile.id);
    let account = ElyStored {
        id: profile.id.clone(),
        username: profile_info.name,
        uuid: profile.id,
        access_token: auth.access_token,
        client_token: auth.client_token,
        skin_url: Some(format!("https://skinsystem.ely.by/skins/{}.png", profile.name)),
        active: true,
    };
    accounts.push(account.clone());
    save(&accounts)?;
    Ok(info(&account))
}

pub fn set_active(id: &str) -> AppResult<()> {
    let mut accounts = load();
    if !accounts.iter().any(|a| a.id == id) { return Err(AppError::NotFound("Ely.by account not found".into())); }
    for a in accounts.iter_mut() { a.active = a.id == id; }
    save(&accounts)
}

pub fn remove(id: &str) -> AppResult<()> {
    let mut accounts = load();
    accounts.retain(|a| a.id != id);
    save(&accounts)
}

pub fn clear_active() -> AppResult<()> {
    let mut accounts = load();
    for a in accounts.iter_mut() { a.active = false; }
    save(&accounts)
}

pub fn active_profile() -> Option<(String, String, String)> {
    let accounts = load();
    let a = accounts.iter().find(|a| a.active)?;
    Some((a.username.clone(), a.uuid.clone(), a.access_token.clone()))
}
