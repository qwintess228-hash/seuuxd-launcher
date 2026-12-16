use crate::error::{AppError, AppResult};
use serde::Deserialize;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn detect() -> Option<String> {
    if let Ok(home) = std::env::var("JAVA_HOME") {
        let candidate = PathBuf::from(home).join("bin").join(java_bin());
        if candidate.exists() { return Some(candidate.to_string_lossy().to_string()); }
    }
    let output = Command::new(java_bin()).arg("-version").output().ok()?;
    if output.status.success() || !output.stderr.is_empty() {
        return Some(java_bin().to_string());
    }
    None
}

pub fn java_bin() -> &'static str {
    if cfg!(windows) { "java.exe" } else { "java" }
}

pub fn required_major(version_id: &str) -> u32 {
    let normalized = version_id.rfind("-1.").map(|i| &version_id[i + 1..]).unwrap_or(version_id);
    if normalized.starts_with('a') || normalized.starts_with('b') {
        return 8;
    }
    if let Some(rest) = normalized.strip_prefix("1.") {
        let mut parts = rest.split('.');
        let minor = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        let patch = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        return match minor {
            0..=16 => 8,
            17 => 17,
            18..=19 => 17,
            20 => if patch >= 5 { 21 } else { 17 },
            21..=99 => 21,
            _ => 21,
        };
    }
    21
}

fn os_name() -> &'static str {
    if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else { "linux" }
}

fn arch_name() -> &'static str {
    if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" }
}

#[derive(Deserialize)]
struct Asset { binary: Binary }
#[derive(Deserialize)]
struct Binary { package: Package }
#[derive(Deserialize)]
struct Package { link: String, name: String }

fn runtime_path(game_dir: &str, major: u32) -> PathBuf {
    Path::new(game_dir).join("runtime").join(format!("java-{major}"))
}

fn executable_in(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("bin").join(java_bin());
    if direct.exists() { return Some(direct); }
    for entry in std::fs::read_dir(dir).ok()? {
        let path = entry.ok()?.path();
        if path.is_dir() {
            let candidate = path.join("bin").join(java_bin());
            if candidate.exists() { return Some(candidate); }
        }
    }
    None
}

pub async fn ensure_java(version_id: &str, game_dir: &str) -> AppResult<String> {
    let major = required_major(version_id);
    let target = runtime_path(game_dir, major);
    if let Some(exe) = executable_in(&target) {
        return Ok(exe.to_string_lossy().to_string());
    }

    std::fs::create_dir_all(&target)?;
    let url = format!(
        "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={}&image_type=jre&os={}&vendor=eclipse",
        arch_name(), os_name()
    );

    let assets: Vec<Asset> = reqwest::Client::builder()
        .user_agent("seuuxd-launcher/0.1.0")
        .build().map_err(|e| AppError::Network(e.to_string()))?
        .get(url).send().await?
        .error_for_status()?
        .json().await?;

    let package = assets.into_iter().next()
        .ok_or_else(|| AppError::NotFound(format!("no Java {major} runtime for this platform")))?
        .binary.package;

    let bytes = reqwest::get(&package.link).await?
        .error_for_status()?.bytes().await?;

    if package.name.ends_with(".zip") {
        extract_zip(&bytes, &target)?;
    } else {
        extract_tar_gz(&bytes, &target)?;
    }

    executable_in(&target)
        .map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| AppError::NotFound("Java extracted but executable not found".into()))
}

fn extract_zip(bytes: &[u8], target: &Path) -> AppResult<()> {
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|e| AppError::Io(e.to_string()))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| AppError::Io(e.to_string()))?;
        let Some(rel) = entry.enclosed_name() else { continue; };
        let out = target.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
        } else {
            if let Some(parent) = out.parent() { std::fs::create_dir_all(parent)?; }
            let mut file = std::fs::File::create(&out)?;
            std::io::copy(&mut entry, &mut file)?;
        }
    }
    Ok(())
}

fn extract_tar_gz(bytes: &[u8], target: &Path) -> AppResult<()> {
    let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(target).map_err(|e| AppError::Io(e.to_string()))?;
    Ok(())
}
