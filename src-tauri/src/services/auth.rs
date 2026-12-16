use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use sha1::{Digest, Sha1};

const DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub skin_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStoreInfo {
    pub active: Option<String>,
    pub accounts: Vec<AccountInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredAccount {
    id: String,
    username: String,
    uuid: String,
    access_token: String,
    refresh_token: String,
    expires_at: i64,
    skin_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct Store {
    active: Option<String>,
    accounts: Vec<StoredAccount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeInfo {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: i64,
    pub interval: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum PollResult {
    Pending,
    SlowDown,
    Success { account: AccountInfo },
    Error { message: String },
}

#[derive(Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: i64,
    interval: i64,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Deserialize)]
struct XblResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: DisplayClaims,
}

#[derive(Deserialize)]
struct DisplayClaims { xui: Vec<Xui> }

#[derive(Deserialize)]
struct Xui { uhs: String }

#[derive(Deserialize)]
struct McLoginResponse { access_token: String, expires_in: i64 }

#[derive(Deserialize)]
struct McProfile {
    id: String,
    name: String,
    skins: Option<Vec<McSkin>>,
}

#[derive(Deserialize)]
struct McSkin { url: String }

fn client() -> reqwest::Client {
    reqwest::Client::builder().user_agent("seuuxd-launcher/0.1.0")
        .build().expect("http client")
}

fn client_id() -> AppResult<String> {
    std::env::var("MICROSOFT_CLIENT_ID")
        .map_err(|_| AppError::Network("MICROSOFT_CLIENT_ID is not set".into()))
}

fn store_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from("."))
        .join("seuuxd-launcher").join("accounts.json")
}

fn load_store() -> Store {
    let path = store_path();
    std::fs::read_to_string(path).ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_store(store: &Store) -> AppResult<()> {
    let path = store_path();
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(&path, serde_json::to_string_pretty(store)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn info(a: &StoredAccount) -> AccountInfo {
    AccountInfo { id: a.id.clone(), username: a.username.clone(), uuid: a.uuid.clone(), skin_url: a.skin_url.clone() }
}

pub fn list_accounts() -> AccountStoreInfo {
    let store = load_store();
    AccountStoreInfo {
        active: store.active.clone(),
        accounts: store.accounts.iter().map(info).collect(),
    }
}

pub fn set_active(id: &str) -> AppResult<()> {
    let mut store = load_store();
    if !store.accounts.iter().any(|a| a.id == id) {
        return Err(AppError::NotFound("account not found".into()));
    }
    store.active = Some(id.to_string());
    save_store(&store)
}

pub fn remove(id: &str) -> AppResult<()> {
    let mut store = load_store();
    store.accounts.retain(|a| a.id != id);
    if store.active.as_deref() == Some(id) { store.active = store.accounts.first().map(|a| a.id.clone()); }
    save_store(&store)
}

pub fn active_profile() -> Option<(String, String, String)> {
    let store = load_store();
    let id = store.active.as_ref()?;
    let account = store.accounts.iter().find(|a| &a.id == id)?;
    Some((account.username.clone(), account.uuid.clone(), account.access_token.clone()))
}

pub async fn begin_login() -> AppResult<DeviceCodeInfo> {
    #[derive(Deserialize)]
    struct Raw { device_code: String, user_code: String, verification_uri: String, expires_in: i64, interval: i64 }
    let raw: Raw = client().post(DEVICE_CODE_URL)
        .form(&[("client_id", client_id()?), ("scope", SCOPE.to_string())])
        .send().await?.error_for_status()?.json().await?;
    Ok(DeviceCodeInfo {
        device_code: raw.device_code, user_code: raw.user_code,
        verification_uri: raw.verification_uri, expires_in: raw.expires_in, interval: raw.interval,
    })
}

async fn exchange_device_code(device_code: &str) -> AppResult<TokenResponse> {
    let response = client().post(TOKEN_URL)
        .form(&[
            ("client_id", client_id()?),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code".to_string()),
            ("device_code", device_code.to_string()),
        ])
        .send().await?;
    Ok(response.json().await?)
}

pub async fn poll_login(device_code: &str) -> AppResult<PollResult> {
    let token = exchange_device_code(device_code).await?;
    if let Some(error) = token.error {
        if error == "authorization_pending" { return Ok(PollResult::Pending); }
        if error == "slow_down" { return Ok(PollResult::SlowDown); }
        return Ok(PollResult::Error { message: token.error_description.unwrap_or(error) });
    }
    let Some(access) = token.access_token else {
        return Ok(PollResult::Error { message: "Microsoft did not return an access token".into() });
    };
    let refresh = token.refresh_token.unwrap_or_default();
    let expires_in = token.expires_in.unwrap_or(3600);
    let account = complete_login(&access, &refresh, expires_in).await?;
    Ok(PollResult::Success { account })
}

async fn complete_login(ms_access: &str, refresh_token: &str, expires_in: i64) -> AppResult<AccountInfo> {
    let xbl: XblResponse = client().post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&serde_json::json!({
            "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}") },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send().await?.error_for_status()?.json().await?;

    let xsts: XblResponse = client().post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&serde_json::json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl.token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send().await?.error_for_status()?.json().await?;

    let uhs = xsts.display_claims.xui.first().map(|x| x.uhs.clone())
        .ok_or_else(|| AppError::Network("Xbox did not return user hash".into()))?;

    let mc: McLoginResponse = client()
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&serde_json::json!({ "identityToken": format!("XBL3.0 x={uhs};{}", xsts.token) }))
        .send().await?.error_for_status()?.json().await?;

    let profile: McProfile = client()
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc.access_token)
        .send().await?.error_for_status()?.json().await?;

    let account = StoredAccount {
        id: profile.id.clone(),
        username: profile.name.clone(),
        uuid: profile.id.clone(),
        access_token: mc.access_token,
        refresh_token: refresh_token.to_string(),
        expires_at: chrono::Utc::now().timestamp() + expires_in,
        skin_url: profile.skins.and_then(|s| s.first().map(|s| s.url.clone())),
    };

    let mut store = load_store();
    store.accounts.retain(|a| a.id != account.id);
    store.accounts.push(account.clone());
    store.active = Some(account.id.clone());
    save_store(&store)?;
    Ok(info(&account))
}

pub async fn refresh_active_if_needed() -> AppResult<()> {
    let store = load_store();
    let Some(active_id) = store.active.clone() else { return Ok(()); };
    let Some(account) = store.accounts.iter().find(|a| a.id == active_id) else { return Ok(()); };
    if account.expires_at > chrono::Utc::now().timestamp() + 120 { return Ok(()); }
    if account.refresh_token.is_empty() {
        return Err(AppError::Network("Microsoft session expired, sign in again".into()));
    }

    let token: TokenResponse = client().post(TOKEN_URL)
        .form(&[
            ("client_id", client_id()?),
            ("grant_type", "refresh_token".to_string()),
            ("refresh_token", account.refresh_token.clone()),
            ("scope", SCOPE.to_string()),
        ])
        .send().await?.json().await?;
    let Some(access) = token.access_token else {
        return Err(AppError::Network(token.error_description.unwrap_or("token refresh failed".into())));
    };
    let refresh = token.refresh_token.unwrap_or_else(|| account.refresh_token.clone());
    let _ = complete_login(&access, &refresh, token.expires_in.unwrap_or(3600)).await?;
    Ok(())
}


fn offline_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from("."))
        .join("seuuxd-launcher").join("offline.txt")
}

pub fn set_offline(name: &str) -> AppResult<()> {
    let name = name.trim();
    if name.is_empty() { return Err(AppError::NotFound("offline nickname is empty".into())); }
    let path = offline_path();
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(&path, name)?;
    let mut store = load_store();
    store.active = None;
    save_store(&store)?;
    let _ = crate::services::ely::clear_active();
    Ok(())
}

pub fn offline_profile() -> Option<(String, String, String)> {
    let name = std::fs::read_to_string(offline_path()).ok()?.trim().to_string();
    if name.is_empty() { return None; }
    let mut hasher = Sha1::new();
    hasher.update(format!("OfflinePlayer:{name}").as_bytes());
    let uuid = hasher.finalize().iter().map(|b| format!("{:02x}", b)).collect::<String>();
    Some((name, uuid, "0".into()))
}
