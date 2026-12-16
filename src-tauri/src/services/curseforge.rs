use crate::error::{AppError, AppResult};
use crate::models::{InstalledMod, ModHit};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const API: &str = "https://api.curseforge.com/v1";
const GAME_ID: u32 = 432;

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("seuuxd-launcher/0.1.0")
        .build().expect("http client")
}

fn api_key() -> AppResult<String> {
    std::env::var("CURSEFORGE_API_KEY")
        .map_err(|_| AppError::Network("CURSEFORGE_API_KEY is not set".into()))
}

fn class_id(kind: &str) -> AppResult<u32> {
    match kind {
        "mod" => Ok(6),
        "resourcepack" => Ok(12),
        "shader" => Ok(6552),
        _ => Err(AppError::NotFound(format!("unknown content kind: {kind}"))),
    }
}

fn loader_type(loader: &str) -> Option<u32> {
    match loader {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

fn folder_for(kind: &str) -> AppResult<&'static str> {
    match kind {
        "mod" => Ok("mods"),
        "shader" => Ok("shaderpacks"),
        "resourcepack" => Ok("resourcepacks"),
        _ => Err(AppError::NotFound(format!("unknown content kind: {kind}"))),
    }
}

#[derive(Deserialize)]
struct SearchResponse { data: Vec<CfMod> }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfMod {
    id: u64,
    name: String,
    slug: String,
    summary: String,
    download_count: u64,
    logo: Option<CfLogo>,
    authors: Vec<CfAuthor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfLogo { thumbnail_url: Option<String> }

#[derive(Deserialize)]
struct CfAuthor { name: String }

#[derive(Deserialize)]
struct FilesResponse { data: Vec<CfFile> }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfFile {
    id: u64,
    display_name: String,
    file_name: String,
    file_date: String,
    download_url: Option<String>,
    dependencies: Vec<CfDependency>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfDependency {
    mod_id: u64,
    relation_type: u32,
}

pub async fn search(query: &str, game_version: &str, loader: &str, kind: &str) -> AppResult<Vec<ModHit>> {
    let mut request = client()
        .get(format!("{API}/mods/search"))
        .header("x-api-key", api_key()?)
        .query(&[
            ("gameId", GAME_ID.to_string()),
            ("classId", class_id(kind)?.to_string()),
            ("searchFilter", query.to_string()),
            ("gameVersion", game_version.to_string()),
            ("pageSize", "20".to_string()),
            ("sortField", "2".to_string()),
            ("sortOrder", "desc".to_string()),
        ]);

    if kind == "mod" {
        if let Some(loader_id) = loader_type(loader) {
            request = request.query(&[("modLoaderType", loader_id.to_string())]);
        }
    }

    let response: SearchResponse = request.send().await?
        .error_for_status()?
        .json().await?;

    Ok(response.data.into_iter().map(|m| ModHit {
        project_id: m.id.to_string(),
        slug: m.slug,
        title: m.name,
        description: m.summary,
        downloads: m.download_count,
        icon_url: m.logo.and_then(|l| l.thumbnail_url),
        author: m.authors.first().map(|a| a.name.clone()).unwrap_or_default(),
    }).collect())
}

async fn files(mod_id: u64, game_version: &str, loader: &str, kind: &str) -> AppResult<Vec<CfFile>> {
    let mut request = client()
        .get(format!("{API}/mods/{mod_id}/files"))
        .header("x-api-key", api_key()?)
        .query(&[("gameVersion", game_version.to_string()), ("pageSize", "50".to_string())]);

    if kind == "mod" {
        if let Some(loader_id) = loader_type(loader) {
            request = request.query(&[("modLoaderType", loader_id.to_string())]);
        }
    }

    let response: FilesResponse = request.send().await?
        .error_for_status()?
        .json().await?;
    let mut list = response.data;
    list.sort_by(|a, b| b.file_date.cmp(&a.file_date));
    Ok(list)
}

fn download_url(file: &CfFile) -> String {
    if let Some(url) = &file.download_url {
        return url.clone();
    }
    let first = file.id / 1000;
    let second = file.id % 1000;
    format!("https://edge.forgecdn.net/files/{first}/{second}/{}", file.file_name)
}

pub async fn install(mod_id: u64, game_version: &str, loader: &str, game_dir: &str, kind: &str) -> AppResult<Vec<String>> {
    let dir = Path::new(game_dir).join(folder_for(kind)?);
    std::fs::create_dir_all(&dir)?;

    let mut queue = vec![mod_id];
    let mut seen = HashSet::new();
    let mut installed = Vec::new();

    while let Some(id) = queue.pop() {
        if !seen.insert(id) { continue; }
        let list = files(id, game_version, loader, kind).await?;
        let Some(file) = list.first() else { continue; };

        let bytes = client().get(download_url(file)).send().await?
            .error_for_status()?.bytes().await?;
        let safe_name = Path::new(&file.file_name).file_name()
            .ok_or_else(|| AppError::NotFound("invalid file name".into()))?;
        std::fs::write(dir.join(safe_name), &bytes)?;
        installed.push(file.display_name.clone());

        for dep in &file.dependencies {
            if dep.relation_type == 3 {
                queue.push(dep.mod_id);
            }
        }
    }

    if installed.is_empty() {
        return Err(AppError::NotFound("no compatible file found".into()));
    }
    Ok(installed)
}

pub fn list(game_dir: &str, kind: &str) -> AppResult<Vec<InstalledMod>> {
    let dir: PathBuf = Path::new(game_dir).join(folder_for(kind)?);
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
    let dir = Path::new(game_dir).join(folder_for(kind)?);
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
    let path = Path::new(game_dir).join(folder_for(kind)?).join(filename);
    if path.exists() { std::fs::remove_file(path)?; }
    Ok(())
}
