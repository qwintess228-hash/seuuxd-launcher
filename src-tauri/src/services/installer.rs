use crate::error::{AppError, AppResult};
use crate::services::{auth, mojang};
use futures::stream::{self, StreamExt};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Prepared {
    pub classpath: String,
    pub main_class: String,
    pub game_args: Vec<String>,
    pub jvm_args: Vec<String>,
    pub natives_dir: PathBuf,
    pub assets_dir: PathBuf,
}

fn os_name() -> &'static str {
    if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" }
}

fn os_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" }
}

fn allowed(rules: &[Value]) -> bool {
    if rules.is_empty() { return true; }
    let mut result = false;
    for rule in rules {
        let action = rule.get("action").and_then(|v| v.as_str()).unwrap_or("allow");
        let matches_os = rule.get("os").map(|os| {
            let name_ok = os.get("name").and_then(|v| v.as_str())
                .map(|n| n == os_name()).unwrap_or(true);
            let arch_ok = os.get("arch").and_then(|v| v.as_str())
                .map(|a| a == os_arch()).unwrap_or(true);
            name_ok && arch_ok
        }).unwrap_or(true);

        if matches_os {
            result = action == "allow";
        }
    }
    result
}

fn arg_values(value: &Value) -> Vec<String> {
    match value {
        Value::String(s) => vec![s.clone()],
        Value::Array(items) => items.iter().flat_map(arg_values).collect(),
        Value::Object(map) => {
            let rules = map.get("rules").and_then(|r| r.as_array()).cloned().unwrap_or_default();
            if allowed(&rules) {
                map.get("value").map(arg_values).unwrap_or_default()
            } else { vec![] }
        }
        _ => vec![],
    }
}

fn replace_placeholders(arg: &str, ctx: &Ctx) -> String {
    arg.replace("${auth_player_name}", &ctx.player_name)
        .replace("${version_name}", &ctx.version_id)
        .replace("${game_directory}", &ctx.game_dir)
        .replace("${assets_root}", &ctx.assets_root)
        .replace("${assets_index_name}", &ctx.asset_index)
        .replace("${auth_uuid}", &ctx.player_uuid)
        .replace("${auth_access_token}", &ctx.access_token)
        .replace("${user_type}", "legacy")
        .replace("${version_type}", "release")
        .replace("${natives_directory}", &ctx.natives_dir)
        .replace("${launcher_name}", "seuuxd-launcher")
        .replace("${launcher_version}", "0.1.0")
        .replace("${classpath}", &ctx.classpath)
        .replace("${game_assets}", &ctx.assets_root)
}

struct Ctx {
    player_name: String,
    player_uuid: String,
    access_token: String,
    version_id: String,
    game_dir: String,
    assets_root: String,
    asset_index: String,
    natives_dir: String,
    classpath: String,
}

async fn download(client: &reqwest::Client, url: &str, path: &Path) -> AppResult<()> {
    if path.exists() { return Ok(()); }
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    let bytes = client.get(url).send().await?
        .error_for_status()?.bytes().await?;
    std::fs::write(path, &bytes)?;
    Ok(())
}

fn native_classifier() -> &'static str {
    if cfg!(windows) { "natives-windows" }
    else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") { "natives-macos-arm64" } else { "natives-macos" }
    } else { "natives-linux" }
}

pub async fn prepare(version_id: &str, game_dir: &str) -> AppResult<Prepared> {
    let manifest = mojang::fetch_versions().await?;
    let entry = manifest.into_iter().find(|v| v.id == version_id)
        .ok_or_else(|| AppError::NotFound(format!("version {version_id} not found")))?;
    let json = mojang::fetch_version_json(&entry.url).await?;
    prepare_json(version_id, game_dir, json).await
}

pub async fn prepare_local(version_id: &str, game_dir: &str) -> AppResult<Prepared> {
    let path = Path::new(game_dir).join("versions").join(version_id).join(format!("{version_id}.json"));
    let text = std::fs::read_to_string(&path)
        .map_err(|_| AppError::NotFound(format!("local version {version_id} not found")))?;
    let json: Value = serde_json::from_str(&text)?;
    prepare_json(version_id, game_dir, json).await
}

pub async fn prepare_json(version_id: &str, game_dir: &str, json: Value) -> AppResult<Prepared> {
    let client = reqwest::Client::builder()
        .user_agent("seuuxd-launcher/0.1.0")
        .build().map_err(|e| AppError::Network(e.to_string()))?;

    let version_dir = Path::new(game_dir).join("versions").join(version_id);
    let libraries_dir = Path::new(game_dir).join("libraries");
    let assets_dir = Path::new(game_dir).join("assets");
    let natives_dir = version_dir.join("natives");
    std::fs::create_dir_all(&version_dir)?;
    std::fs::create_dir_all(&libraries_dir)?;
    std::fs::create_dir_all(&natives_dir)?;

    let client_jar = version_dir.join(format!("{version_id}.jar"));
    if let Some(url) = json.pointer("/downloads/client/url").and_then(|v| v.as_str()) {
        download(&client, url, &client_jar).await?;
    }

    let mut classpath = vec![client_jar.to_string_lossy().to_string()];
    if let Some(libs) = json.get("libraries").and_then(|v| v.as_array()) {
        for lib in libs {
            let rules = lib.get("rules").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if !allowed(&rules) { continue; }

            if let Some(artifact) = lib.pointer("/downloads/artifact") {
                if let (Some(path), Some(url)) = (
                    artifact.get("path").and_then(|v| v.as_str()),
                    artifact.get("url").and_then(|v| v.as_str()),
                ) {
                    let target = libraries_dir.join(path);
                    download(&client, url, &target).await?;
                    if !path.contains("natives") {
                        classpath.push(target.to_string_lossy().to_string());
                    }
                }
            }

            if let Some(classifiers) = lib.pointer("/downloads/classifiers").and_then(|v| v.as_object()) {
                if let Some(native) = classifiers.get(native_classifier()) {
                    if let (Some(path), Some(url)) = (
                        native.get("path").and_then(|v| v.as_str()),
                        native.get("url").and_then(|v| v.as_str()),
                    ) {
                        let target = libraries_dir.join(path);
                        download(&client, url, &target).await?;
                        extract_natives(&target, &natives_dir)?;
                    }
                }
            }
        }
    }

    let assets_root = assets_dir.to_string_lossy().to_string();
    let asset_index = json.pointer("/assetIndex/id").and_then(|v| v.as_str())
        .unwrap_or("legacy").to_string();
    if let Some(url) = json.pointer("/assetIndex/url").and_then(|v| v.as_str()) {
        let index_path = assets_dir.join("indexes").join(format!("{asset_index}.json"));
        download(&client, url, &index_path).await?;
        download_assets(&client, &index_path, &assets_dir).await?;
    }

    let sep = if cfg!(windows) { ";" } else { ":" };
    let classpath_str = classpath.join(sep);
    let natives_str = natives_dir.to_string_lossy().to_string();

    let (player_name, player_uuid, access_token) = auth::active_profile()
        .or_else(|| crate::services::ely::active_profile())
        .or_else(|| auth::offline_profile())
        .unwrap_or_else(|| ("Player".into(), "00000000000000000000000000000000".into(), "0".into()));

    let ctx = Ctx {
        player_name,
        player_uuid,
        access_token,
        version_id: version_id.to_string(),
        game_dir: game_dir.to_string(),
        assets_root,
        asset_index: asset_index.clone(),
        natives_dir: natives_str,
        classpath: classpath_str.clone(),
    };

    let mut game_args = Vec::new();
    if let Some(args) = json.pointer("/arguments/game") {
        for arg in arg_values(args) { game_args.push(replace_placeholders(&arg, &ctx)); }
    } else if let Some(legacy) = json.get("minecraftArguments").and_then(|v| v.as_str()) {
        for arg in legacy.split_whitespace() { game_args.push(replace_placeholders(arg, &ctx)); }
    }

    let mut jvm_args = Vec::new();
    if let Some(args) = json.pointer("/arguments/jvm") {
        for arg in arg_values(args) {
            if arg == "-cp" || arg == "${classpath}" { continue; }
            let value = replace_placeholders(&arg, &ctx);
            if value.contains("-cp") || value == classpath_str { continue; }
            jvm_args.push(value);
        }
    }

    let main_class = json.get("mainClass").and_then(|v| v.as_str())
        .unwrap_or("net.minecraft.client.main.Main").to_string();

    Ok(Prepared {
        classpath: classpath_str,
        main_class,
        game_args,
        jvm_args,
        natives_dir,
        assets_dir,
    })
}

fn extract_natives(jar: &Path, target: &Path) -> AppResult<()> {
    let file = std::fs::File::open(jar)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| AppError::Io(e.to_string()))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| AppError::Io(e.to_string()))?;
        if let Some(rel) = entry.enclosed_name() {
            let out = target.join(rel);
            if entry.is_dir() { std::fs::create_dir_all(&out)?; }
            else {
                if let Some(parent) = out.parent() { std::fs::create_dir_all(parent)?; }
                let mut f = std::fs::File::create(&out)?;
                std::io::copy(&mut entry, &mut f)?;
            }
        }
    }
    Ok(())
}

async fn download_assets(client: &reqwest::Client, index_path: &Path, assets_dir: &Path) -> AppResult<()> {
    let text = std::fs::read_to_string(index_path)?;
    let index: Value = serde_json::from_str(&text)?;
    let objects = index.get("objects").and_then(|v| v.as_object())
        .ok_or_else(|| AppError::NotFound("asset index has no objects".into()))?;

    let jobs: Vec<(String, String)> = objects.values().filter_map(|obj| {
        Some((obj.get("hash")?.as_str()?.to_string(), obj.get("hash")?.as_str()?.to_string()))
    }).collect();

    stream::iter(jobs)
        .map(|(hash, _)| {
            let client = client.clone();
            let dir = assets_dir.to_path_buf();
            async move {
                let prefix = &hash[..2];
                let path = dir.join("objects").join(prefix).join(&hash);
                let url = format!("https://resources.download.minecraft.net/{prefix}/{hash}");
                download(&client, &url, &path).await
            }
        })
        .buffer_unordered(16)
        .collect::<Vec<AppResult<()>>>()
        .await
        .into_iter()
        .collect::<AppResult<()>>()
}
