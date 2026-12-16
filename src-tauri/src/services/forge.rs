use crate::error::{AppError, AppResult};
use crate::services::java;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn client() -> reqwest::Client {
    reqwest::Client::builder().user_agent("seuuxd-launcher/0.1.0")
        .build().expect("http client")
}

async fn latest_installed(game_dir: &str, prefix: &str) -> AppResult<String> {
    let dir = Path::new(game_dir).join("versions");
    let mut best: Option<(SystemTime, String)> = None;
    let entries = std::fs::read_dir(&dir)?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() { continue; }
        let id = entry.file_name().to_string_lossy().to_string();
        if !id.starts_with(prefix) { continue; }
        if !path.join(format!("{id}.json")).exists() { continue; }
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        if best.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
            best = Some((modified, id));
        }
    }
    best.map(|(_, id)| id)
        .ok_or_else(|| AppError::NotFound(format!("{prefix} installation not found")))
}

fn ensure_profiles(game_dir: &str) -> AppResult<()> {
    let path = Path::new(game_dir).join("launcher_profiles.json");
    if !path.exists() {
        std::fs::create_dir_all(game_dir)?;
        std::fs::write(path, r#"{"profiles":{},"settings":{},"version":3}"#)?;
    }
    Ok(())
}

async fn run_installer(installer: &Path, game_dir: &str, java_path: &str) -> AppResult<()> {
    let status = tokio::process::Command::new(java_path)
        .arg("-jar").arg(installer)
        .arg("--installClient")
        .current_dir(game_dir)
        .status().await
        .map_err(|e| AppError::Launch(format!("installer failed to start: {e}")))?;
    if !status.success() {
        return Err(AppError::Launch(format!("installer exited with {status}")));
    }
    Ok(())
}

pub async fn install_forge(game_version: &str, game_dir: &str) -> AppResult<String> {
    ensure_profiles(game_dir)?;
    let promos: Value = client()
        .get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
        .send().await?.error_for_status()?.json().await?;
    let promos = promos.get("promos").and_then(|v| v.as_object())
        .ok_or_else(|| AppError::NotFound("Forge promotions unavailable".into()))?;

    let forge_version = promos.get(&format!("{game_version}-recommended"))
        .or_else(|| promos.get(&format!("{game_version}-latest")))
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::NotFound(format!("no Forge build for {game_version}")))?
        .to_string();

    let url = format!(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/{mc}-{forge}/forge-{mc}-{forge}-installer.jar",
        mc = game_version, forge = forge_version
    );
    let tmp = Path::new(game_dir).join("forge-installer.jar");
    let bytes = client().get(&url).send().await?.error_for_status()?.bytes().await?;
    std::fs::write(&tmp, &bytes)?;

    let java = java::ensure_java(game_version, game_dir).await?;
    run_installer(&tmp, game_dir, &java).await?;
    let _ = std::fs::remove_file(&tmp);

    latest_installed(game_dir, "forge-").await
}

pub async fn install_neoforge(game_version: &str, game_dir: &str) -> AppResult<String> {
    ensure_profiles(game_dir)?;
    let prefix = if game_version == "1.20.1" {
        "47.".to_string()
    } else if let Some(rest) = game_version.strip_prefix("1.") {
        let mut parts = rest.split('.');
        let minor = parts.next().unwrap_or("0");
        let patch = parts.next().unwrap_or("0");
        format!("{minor}.{patch}.")
    } else {
        return Err(AppError::NotFound("unsupported NeoForge game version".into()));
    };

    let versions: Vec<String> = client()
        .get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge")
        .send().await?.error_for_status()?.json().await?
        .get("versions").and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_default();

    let version = versions.into_iter()
        .filter(|v| v.starts_with(&prefix))
        .max_by(|a, b| version_key(a).cmp(&version_key(b)))
        .ok_or_else(|| AppError::NotFound(format!("no NeoForge build for {game_version}")))?;

    let url = format!(
        "https://maven.neoforged.net/releases/net/neoforged/neoforge/{v}/neoforge-{v}-installer.jar",
        v = version
    );
    let tmp = Path::new(game_dir).join("neoforge-installer.jar");
    let bytes = client().get(&url).send().await?.error_for_status()?.bytes().await?;
    std::fs::write(&tmp, &bytes)?;

    let java = java::ensure_java(game_version, game_dir).await?;
    run_installer(&tmp, game_dir, &java).await?;
    let _ = std::fs::remove_file(&tmp);

    latest_installed(game_dir, "neoforge-").await
}

fn version_key(value: &str) -> Vec<u32> {
    value.split('.').filter_map(|p| p.parse::<u32>().ok()).collect()
}

pub fn installer_cache_dir(game_dir: &str) -> PathBuf { Path::new(game_dir).to_path_buf() }
