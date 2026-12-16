use crate::error::{AppError, AppResult};
use crate::models::{InstalledMod, ModHit};
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const API: &str = "https://api.modrinth.com/v2";
const UA: &str = "seuuxd-launcher/0.1.0 (contact: local)";

fn client() -> reqwest::Client {
    reqwest::Client::builder().user_agent(UA).build().expect("http client")
}

fn folder_for(kind: &str) -> AppResult<&'static str> {
    match kind {
        "mod" => Ok("mods"),
        "shader" => Ok("shaderpacks"),
        "resourcepack" => Ok("resourcepacks"),
        _ => Err(AppError::NotFound(format!("unknown content kind: {kind}"))),
    }
}

fn project_type(kind: &str) -> AppResult<&'static str> {
    match kind {
        "mod" => Ok("mod"),
        "shader" => Ok("shader"),
        "resourcepack" => Ok("resourcepack"),
        _ => Err(AppError::NotFound(format!("unknown content kind: {kind}"))),
    }
}

#[derive(Deserialize)]
struct SearchResponse { hits: Vec<SearchHit> }

#[derive(Deserialize)]
struct SearchHit {
    project_id: String,
    slug: String,
    title: String,
    description: String,
    downloads: u64,
    icon_url: Option<String>,
    author: String,
}

#[derive(Deserialize)]
struct ModVersion {
    name: String,
    version_number: String,
    files: Vec<ModFile>,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct ModFile { url: String, filename: String, primary: bool }

#[derive(Deserialize)]
struct Dependency {
    project_id: Option<String>,
    dependency_type: String,
}

pub async fn search(query: &str, game_version: &str, loader: &str, kind: &str) -> AppResult<Vec<ModHit>> {
    let ptype = project_type(kind)?;
    let facets = if ptype == "mod" {
        format!(r#"[["project_type:mod"],["versions:{}"],["categories:{}"]]"#, game_version, loader)
    } else {
        format!(r#"[["project_type:{}"],["versions:{}"]]"#, ptype, game_version)
    };

    let response: SearchResponse = client()
        .get(format!("{API}/search"))
        .query(&[("query", query), ("limit", "20"), ("facets", facets.as_str())])
        .send().await?
        .error_for_status()?
        .json().await?;

    Ok(response.hits.into_iter().map(|h| ModHit {
        project_id: h.project_id,
        slug: h.slug,
        title: h.title,
        description: h.description,
        downloads: h.downloads,
        icon_url: h.icon_url,
        author: h.author,
    }).collect())
}

async fn versions(project_id: &str, game_version: &str, loader: &str, kind: &str) -> AppResult<Vec<ModVersion>> {
    let game_versions = format!(r#"["{}"]"#, game_version);
    let mut request = client()
        .get(format!("{API}/project/{project_id}/version"))
        .query(&[("game_versions", game_versions.as_str())]);

    if project_type(kind)? == "mod" {
        let loaders = format!(r#"["{}"]"#, loader);
        request = request.query(&[("loaders", loaders.as_str())]);
    }

    let list: Vec<ModVersion> = request.send().await?
        .error_for_status()?
        .json().await?;
    Ok(list)
}

fn content_dir(game_dir: &str, kind: &str) -> AppResult<PathBuf> {
    Ok(Path::new(game_dir).join(folder_for(kind)?))
}

pub async fn install(project_id: &str, game_version: &str, loader: &str, game_dir: &str, kind: &str) -> AppResult<Vec<String>> {
    let dir = content_dir(game_dir, kind)?;
    std::fs::create_dir_all(&dir)?;

    let mut queue = vec![project_id.to_string()];
    let mut seen = HashSet::new();
    let mut installed = Vec::new();

    while let Some(pid) = queue.pop() {
        if !seen.insert(pid.clone()) { continue; }
        let list = versions(&pid, game_version, loader, kind).await?;
        let Some(version) = list.into_iter().next() else { continue; };
        let file = version.files.iter().find(|f| f.primary)
            .or_else(|| version.files.first());
        let Some(file) = file else { continue; };

        let bytes = client().get(&file.url).send().await?
            .error_for_status()?.bytes().await?;
        let safe_name = Path::new(&file.filename).file_name()
            .ok_or_else(|| AppError::NotFound("invalid file name".into()))?;
        std::fs::write(dir.join(safe_name), &bytes)?;
        installed.push(format!("{} {}", version.name, version.version_number));

        for dep in version.dependencies {
            if dep.dependency_type == "required" {
                if let Some(dep_id) = dep.project_id { queue.push(dep_id); }
            }
        }
    }

    if installed.is_empty() {
        return Err(AppError::NotFound("no compatible version found".into()));
    }
    Ok(installed)
}

pub fn list(game_dir: &str, kind: &str) -> AppResult<Vec<InstalledMod>> {
    let dir = content_dir(game_dir, kind)?;
    if !dir.exists() { return Ok(vec![]); }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() { continue; }
        let filename = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let enabled = !filename.ends_with(".disabled");
        if !(filename.ends_with(".jar") || filename.ends_with(".zip")
            || filename.ends_with(".jar.disabled") || filename.ends_with(".zip.disabled")) {
            continue;
        }
        let meta = entry.metadata()?;
        let name = filename
            .trim_end_matches(".disabled")
            .trim_end_matches(".jar")
            .trim_end_matches(".zip")
            .to_string();
        out.push(InstalledMod { filename, name, enabled, size: meta.len() });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

pub fn toggle(game_dir: &str, kind: &str, filename: &str, enabled: bool) -> AppResult<()> {
    let dir = content_dir(game_dir, kind)?;
    let current = dir.join(filename);
    if !current.exists() { return Err(AppError::NotFound(filename.into())); }
    let target = if enabled {
        if filename.ends_with(".disabled") {
            dir.join(filename.trim_end_matches(".disabled"))
        } else { return Ok(()); }
    } else if filename.ends_with(".jar") || filename.ends_with(".zip") {
        dir.join(format!("{filename}.disabled"))
    } else { return Ok(()); };
    std::fs::rename(current, target)?;
    Ok(())
}

pub fn remove(game_dir: &str, kind: &str, filename: &str) -> AppResult<()> {
    let path = content_dir(game_dir, kind)?.join(filename);
    if path.exists() { std::fs::remove_file(path)?; }
    Ok(())
}


fn sha1_file(path: &Path) -> AppResult<String> {
    let bytes = std::fs::read(path)?;
    let mut hasher = Sha1::new();
    hasher.update(&bytes);
    Ok(hasher.finalize().iter().map(|b| format!("{:02x}", b)).collect())
}

pub async fn update_mods(game_dir: &str, game_version: &str, loader: &str) -> AppResult<Vec<String>> {
    let dir = mods_dir(game_dir);
    if !dir.exists() { return Ok(vec![]); }

    let mut by_hash: HashMap<String, String> = HashMap::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        let filename = entry.file_name().to_string_lossy().to_string();
        if !filename.ends_with(".jar") || !path.is_file() { continue; }
        by_hash.insert(sha1_file(&path)?, filename);
    }
    if by_hash.is_empty() { return Ok(vec![]); }

    let body = serde_json::json!({
        "hashes": by_hash.keys().cloned().collect::<Vec<_>>(),
        "algorithm": "sha1",
        "loaders": [loader],
        "game_versions": [game_version]
    });

    let updates: serde_json::Map<String, serde_json::Value> = client()
        .post(format!("{API}/version_files/update"))
        .json(&body)
        .send().await?
        .error_for_status()?
        .json().await?;

    let mut updated = Vec::new();
    for (old_hash, version) in updates {
        let Some(old_filename) = by_hash.get(&old_hash) else { continue; };
        let files = version.get("files").and_then(|f| f.as_array());
        let Some(files) = files else { continue; };
        let file = files.iter().find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
            .or_else(|| files.first());
        let Some(file) = file else { continue; };
        let new_hash = file.pointer("/hashes/sha1").and_then(|h| h.as_str()).unwrap_or("");
        if new_hash == old_hash { continue; }

        let Some(url) = file.get("url").and_then(|u| u.as_str()) else { continue; };
        let Some(new_filename) = file.get("filename").and_then(|f| f.as_str()) else { continue; };
        let safe_name = Path::new(new_filename).file_name()
            .ok_or_else(|| AppError::NotFound("invalid mod file name".into()))?;
        let bytes = client().get(url).send().await?.error_for_status()?.bytes().await?;
        std::fs::write(dir.join(safe_name), &bytes)?;
        if safe_name != std::ffi::OsStr::new(old_filename) {
            let _ = std::fs::remove_file(dir.join(old_filename));
        }
        let name = version.get("name").and_then(|n| n.as_str()).unwrap_or(new_filename);
        updated.push(name.to_string());
    }
    Ok(updated)
}
