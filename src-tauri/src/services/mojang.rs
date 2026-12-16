use crate::error::{AppError, AppResult};
use crate::models::Version;
use serde::Deserialize;

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Deserialize)]
struct Manifest { versions: Vec<RawVersion> }

#[derive(Deserialize)]
struct RawVersion {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "releaseTime")]
    release_time: String,
    url: String,
}

pub async fn fetch_versions() -> AppResult<Vec<Version>> {
    let manifest: Manifest = reqwest::get(MANIFEST).await?.json().await?;
    Ok(manifest.versions.into_iter().map(|v| Version {
        id: v.id, kind: v.kind, release_time: v.release_time, url: v.url,
    }).collect())
}

pub async fn fetch_version_json(url: &str) -> AppResult<serde_json::Value> {
    let value = reqwest::get(url).await?.json().await?;
    Ok(value)
}

pub fn require_id(id: &str) -> AppResult<()> {
    if id.trim().is_empty() { return Err(AppError::NotFound("empty version id".into())); }
    Ok(())
}
