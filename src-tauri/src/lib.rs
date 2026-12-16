mod commands;
mod error;
mod models;
mod services;

pub fn run() {
    tracing_subscriber::fmt().with_env_filter("info").init();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::versions::get_versions,
            commands::versions::get_local_versions,
            commands::launch::launch_game,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::detect_java,
            commands::diagnostics::diagnose_crash,
            commands::modrinth::search_content,
            commands::modrinth::install_content,
            commands::modrinth::list_content,
            commands::modrinth::toggle_content,
            commands::modrinth::remove_content,
            commands::modrinth::update_mods,
            commands::fabric::install_fabric,
            commands::quilt::install_quilt,
            commands::forge::install_forge,
            commands::forge::install_neoforge,
            commands::auth::begin_microsoft_login,
            commands::auth::poll_microsoft_login,
            commands::auth::list_accounts,
            commands::auth::set_active_account,
            commands::auth::remove_account,
            commands::auth::use_offline_account,
            commands::ely::login_ely,
            commands::ely::list_ely_accounts,
            commands::ely::set_active_ely,
            commands::ely::remove_ely,
            commands::modpack::export_modpack,
            commands::modpack::import_modpack,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
