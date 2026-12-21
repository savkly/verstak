//! Окно «Верстака»: Tauri-команды, наблюдатель за базой и фоновая синхронизация.

mod commands;
mod error;
mod mac;
mod onboarding;
mod scheduler;
mod state;
mod syncer;
mod watcher;

use std::sync::Arc;

use chrono::Local;
use tauri::Manager;
use verstak_core::Store;

use crate::state::AppState;
use crate::syncer::SyncHandle;

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let path = Store::default_path()?;
    let mut store = Store::open(&path)?;
    onboarding::seed_if_needed(&mut store, Local::now().naive_local())?;

    // У синхронизации и наблюдателя свои соединения: окно их не ждёт.
    let sync = Arc::new(SyncHandle::spawn(Store::open(&path)?)?);
    watcher::spawn(app.handle().clone(), path.clone())?;
    app.manage(AppState::new(store, path, sync));
    Ok(())
}

fn main() {
    let result = tauri::Builder::default()
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::boards,
            commands::create_board,
            commands::rename_board,
            commands::delete_board,
            commands::board_view,
            commands::create_column,
            commands::update_column,
            commands::move_column,
            commands::delete_column,
            commands::create_task,
            commands::task,
            commands::update_task,
            commands::move_task,
            commands::delete_task,
            commands::search,
            commands::set_item_done,
            commands::agenda,
            commands::parse_due,
            commands::templates,
            commands::create_template,
            commands::update_template,
            commands::delete_template,
            commands::create_task_from_event,
            mac::events,
            mac::sync_status,
            mac::set_sync_enabled,
            mac::sync_now,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("не удалось запустить «Верстак»: {error}");
        std::process::exit(1);
    }
}
