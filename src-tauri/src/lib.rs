mod commands;
mod launcher;
mod model;
#[cfg(target_os = "windows")]
mod shortcut;
mod store;
mod validate;
mod window_behavior;

use commands::AppState;
use std::sync::Mutex;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .manage(window_behavior::CloseBehavior::default())
        .on_window_event(window_behavior::on_window_event)
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let path = dir.join(store::DATA_FILE);
            let store = store::Store::load(path);
            app.manage(AppState(Mutex::new(store)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::load_data,
            window_behavior::set_close_behavior,
            commands::create_category,
            commands::rename_category,
            commands::delete_category,
            commands::move_category,
            commands::create_link,
            commands::update_link,
            commands::update_link_args,
            commands::delete_link,
            commands::delete_links,
            commands::move_links_to_category,
            commands::move_link,
            commands::place_link,
            commands::place_category,
            commands::import_paths,
            commands::open_link,
            commands::reveal_link
        ])
        .run(tauri::generate_context!())
        .expect("error while running LaunchDock");
}
