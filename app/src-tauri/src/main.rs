//! Desktop application. It only shows what the core computes.

// No console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod editor;
mod feedback;
mod journal;
mod mail;
mod print;
mod results;
mod settings;
mod stopping;
mod students;
mod updates;

fn main() {
    tauri::Builder::default()
        .manage(stopping::Stopping::default())
        .manage(mail::Outbox::default())
        .manage(journal::Journal::default())
        .manage(updates::Updates::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::models,
            commands::projects_folder,
            commands::create_project,
            commands::upgrade,
            commands::read_pages,
            commands::page_boxes,
            commands::page_image,
            commands::set_box,
            commands::undo_ticked,
            commands::set_verified,
            commands::marks,
            commands::compute_marks,
            commands::update_strategy,
            commands::import_scans,
            commands::subject,
            commands::prepare,
            commands::convert_source,
            commands::use_source,
            commands::open_document,
            editor::open_draft,
            editor::read_draft,
            editor::change_draft,
            editor::preview_draft,
            editor::save_draft,
            students::students,
            students::choose_students,
            students::associate,
            students::set_association,
            students::name_image,
            print::print_choices,
            print::print_pages,
            print::print_page,
            print::print_sheets,
            mail::mail_defaults,
            mail::has_amc_password,
            mail::prepare_mails,
            mail::send_mails,
            mail::send_test_mail,
            stopping::stop,
            results::exports_absent,
            results::export,
            results::annotated_count,
            results::annotate,
            feedback::error_kind,
            feedback::program,
            feedback::open_issue,
            journal::write_journal,
            journal::journal_file,
            results::open_result,
            results::show_result,
            settings::settings,
            settings::save_settings,
            updates::look_for_update,
            updates::download_update,
            updates::install_update,
            updates::open_release,
        ])
        .run(tauri::generate_context!())
        .expect("the application cannot start");
}
