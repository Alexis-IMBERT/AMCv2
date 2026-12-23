//! Desktop application. It only shows what the core computes.

// No console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::upgrade,
            commands::read_pages,
            commands::page_boxes,
            commands::page_image,
            commands::set_ticked,
            commands::undo_ticked,
            commands::marks,
            commands::compute_marks,
            commands::update_strategy,
            commands::import_scans,
            commands::subject,
            commands::prepare,
            commands::open_document,
        ])
        .run(tauri::generate_context!())
        .expect("the application cannot start");
}
