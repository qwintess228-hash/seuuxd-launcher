use crate::error::{AppError, AppResult};
use crate::services::{installer, mojang};
use serde_json::{json, Value};
use std::path::Path;

fn maven_library(name: &str, base: &str) -> Option<Value> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 { return None; }
    let group = parts[0];
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).copied();
    let group_path = group.replace('.', "/");
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    let path = format!("{group_path}/{artifact}/{version}/{file}");
    let base = base.trim_end_matches('/');
    Some(json!({
        "name": name,
        "downloads": { "artifact": { "path": path, "url": format!("{base}/{path}") } }
    }))
}

fn merge_arguments(target: &mut Value, extra: &Value, key: &str) {
    let extra_args = extra.pointer(&format!("/arguments/{key}")).and_then(|v| v.as_array());
    let Some(extra_args) = extra_args else { return; };
    let target_args = target.pointer_mut(&format!("/arguments/{key}"));
    match target_args {
        Some(Value::Array(arr)) => arr.extend(extra_args.iter().cloned()),
        _ => {
            target["arguments"][key] = Value::Array(extra_args.clone());
        }
    }
}

pub async fn install_quilt(game_version: &str, game_dir: &str) -> AppResult<String> {
    let client = reqwest::Client::builder()
        .user_agent("seuuxd-launcher/0.1.0")
        .build().map_err(|e| AppError::Network(e.to_string()))?;

    let loaders: Value = client
        .get(format!("https://meta.quiltmc.org/v3/versions/loader/{game_version}"))
        .send().await?.error_for_status()?.json().await?;

    let loader_version = loaders.as_array()
        .and_then(|arr| arr.iter().find(|v| v.pointer("/loader/stable").and_then(|s| s.as_bool()).unwrap_or(false))
            .or_else(|| arr.first()))
        .and_then(|v| v.pointer("/loader/version").and_then(|v| v.as_str()))
        .ok_or_else(|| AppError::NotFound(format!("no Quilt loader for {game_version}")))?
        .to_string();

    let profile: Value = client
        .get(format!("https://meta.quiltmc.org/v3/versions/loader/{game_version}/{loader_version}/profile/json"))
        .send().await?.error_for_status()?.json().await?;

    let manifest = mojang::fetch_versions().await?;
    let entry = manifest.into_iter().find(|v| v.id == game_version)
        .ok_or_else(|| AppError::NotFound(format!("vanilla {game_version} not found")))?;
    let mut merged = mojang::fetch_version_json(&entry.url).await?;

    let fabric_id = format!("quilt-loader-{loader_version}-{game_version}");
    merged["id"] = json!(fabric_id);
    if let Some(main_class) = profile.get("mainClass") { merged["mainClass"] = main_class.clone(); }

    if let Some(libs) = profile.get("libraries").and_then(|v| v.as_array()) {
        let normalized: Vec<Value> = libs.iter().filter_map(|lib| {
            let name = lib.get("name").and_then(|v| v.as_str())?;
            let base = lib.get("url").and_then(|v| v.as_str())
                .unwrap_or("https://maven.fabricmc.net/");
            let mut item = maven_library(name, base)?;
            if let Some(sha1) = lib.get("sha1") { item["downloads"]["artifact"]["sha1"] = sha1.clone(); }
            Some(item)
        }).collect();
        if let Some(arr) = merged.get_mut("libraries").and_then(|v| v.as_array_mut()) {
            arr.extend(normalized);
        } else {
            merged["libraries"] = Value::Array(normalized);
        }
    }

    merge_arguments(&mut merged, &profile, "game");
    merge_arguments(&mut merged, &profile, "jvm");

    let dir = Path::new(game_dir).join("versions").join(&fabric_id);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{fabric_id}.json")), serde_json::to_string_pretty(&merged)?)?;

    let _ = installer::prepare_json(&fabric_id, game_dir, merged.clone()).await?;
    Ok(fabric_id)
}
