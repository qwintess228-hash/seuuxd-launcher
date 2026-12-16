use crate::error::{AppError, AppResult};
use crate::models::Settings;
use crate::services::installer::Prepared;
use std::process::Command;

pub fn spawn(prepared: &Prepared, settings: &Settings) -> AppResult<String> {
    let java = settings.java_path.clone().unwrap_or_else(|| "java".into());
    let mut cmd = Command::new(java);
    cmd.current_dir(&settings.game_dir);
    cmd.arg(format!("-Xmx{}M", settings.memory_mb));

    for arg in settings.jvm_args.split_whitespace() { cmd.arg(arg); }
    for arg in &prepared.jvm_args { cmd.arg(arg); }

    cmd.arg(format!("-Djava.library.path={}", prepared.natives_dir.to_string_lossy()));
    cmd.arg("-cp").arg(&prepared.classpath);
    cmd.arg(&prepared.main_class);
    for arg in &prepared.game_args { cmd.arg(arg); }

    let child = cmd.spawn().map_err(|e| AppError::Launch(e.to_string()))?;
    Ok(format!("Игра запущена (PID {})", child.id()))
}
