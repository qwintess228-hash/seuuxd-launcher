use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const FORMAT: &str = "seuuxd-modpack/1";
const ROOT_FILES: &[&str] = &["options.txt", "servers.dat"];
const ROOT_DIRS: &[&str] = &["mods", "config", "defaultconfigs", "resourcepacks", "shaderpacks"];

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Manifest {
    format: String,
    name: String,
    game_version: String,
    loader: String,
    created_at: String,
    files: Vec<PackFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PackFile { path: String, size: u64, sha1: String }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult { pub path: String, pub files: usize, pub bytes: u64 }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub name: String,
    pub game_version: String,
    pub loader: String,
    pub files: usize,
    pub version_id: Option<String>,
    pub install_error: Option<String>,
}

fn sha1_hex(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

fn sanitize(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect();
    let s = s.trim().replace(' ', "-");
    if s.is_empty() { "modpack".into() } else { s }
}

fn collect(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if !dir.exists() { return Ok(()); }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() { collect(&path, base, out)?; }
        else if path.is_file() { out.push(path); }
    }
    Ok(())
}

pub fn export(
    game_dir: &str,
    output: Option<String>,
    name: &str,
    game_version: &str,
    loader: &str,
) -> AppResult<ExportResult> {
    let base = Path::new(game_dir);
    if !base.exists() { return Err(AppError::NotFound("game directory not found".into())); }

    let mut files = Vec::new();
    for dir in ROOT_DIRS { collect(&base.join(dir), base, &mut files)?; }
    for file in ROOT_FILES {
        let p = base.join(file);
        if p.is_file() { files.push(p); }
    }
    files.sort();

    let path = if let Some(p) = output.filter(|p| !p.trim().is_empty()) {
        PathBuf::from(p)
    } else {
        dirs::download_dir().unwrap_or_else(|| base.to_path_buf())
            .join(format!("{}.seuuxdpack", sanitize(name)))
    };
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }

    let file = File::create(&path)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut entries = Vec::new();
    for f in &files {
        let rel = f.strip_prefix(base).unwrap_or(f);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(f)?;
        entries.push(PackFile { path: rel_str.clone(), size: bytes.len() as u64, sha1: sha1_hex(&bytes) });
        zip.start_file(format!("overrides/{rel_str}"), options)
            .map_err(|e| AppError::Io(e.to_string()))?;
        zip.write_all(&bytes)?;
    }

    let manifest = Manifest {
        format: FORMAT.into(),
        name: name.to_string(),
        game_version: game_version.to_string(),
        loader: loader.to_string(),
        created_at: chrono::Utc::now().to_rfc3339(),
        files: entries,
    };
    zip.start_file("manifest.json", options).map_err(|e| AppError::Io(e.to_string()))?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    zip.finish().map_err(|e| AppError::Io(e.to_string()))?;

    Ok(ExportResult {
        path: path.to_string_lossy().to_string(),
        files: manifest.files.len(),
        bytes: std::fs::metadata(&path)?.len(),
    })
}

pub fn import(path: &str, game_dir: &str) -> AppResult<ImportResult> {
    let base = Path::new(game_dir);
    std::fs::create_dir_all(base)?;
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file).map_err(|e| AppError::Io(e.to_string()))?;

    let manifest: Manifest = {
        let mut m = archive.by_name("manifest.json").map_err(|_| AppError::NotFound("manifest.json not found".into()))?;
        let mut buf = String::new();
        m.read_to_string(&mut buf)?;
        serde_json::from_str(&buf)?
    };
    if manifest.format != FORMAT {
        return Err(AppError::NotFound("unsupported modpack format".into()));
    }

    let mut count = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| AppError::Io(e.to_string()))?;
        let Some(name) = entry.enclosed_name() else { continue; };
        let name = name.to_path_buf();
        if !name.starts_with("overrides") || entry.is_dir() { continue; }
        let rel = name.strip_prefix("overrides").unwrap_or(&name);
        if rel.as_os_str().is_empty() { continue; }
        let dest = base.join(rel);
        if let Some(parent) = dest.parent() { std::fs::create_dir_all(parent)?; }
        let mut out = File::create(&dest)?;
        std::io::copy(&mut entry, &mut out)?;
        count += 1;
    }

    Ok(ImportResult {
        name: manifest.name,
        game_version: manifest.game_version,
        loader: manifest.loader,
        files: count,
        version_id: None,
        install_error: None,
    })
}
