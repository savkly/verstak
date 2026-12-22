//! Окно «Верстака»: Tauri-команды, наблюдатель за базой и фоновая синхронизация.

mod commands;
mod dialog;
mod error;
mod external;
mod instance;
mod lifecycle;
mod mac;
mod onboarding;
mod scheduler;
mod state;
mod syncer;
mod watcher;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Local;
use tauri::Manager;
use verstak_core::Store;

use crate::instance::LockError;
use crate::lifecycle::QuitState;
use crate::state::AppState;
use crate::syncer::SyncHandle;

const ALREADY_RUNNING: &str = "Верстак уже запущен. Найдите его окно в Dock.";

/// Всё, что нужно открыть до появления окна.
struct Boot {
    path: PathBuf,
    store: Store,
    sync: Arc<SyncHandle>,
    /// Держит блокировку экземпляра до конца процесса.
    _lock: File,
}

/// Исход неудачного запуска: что показать и с каким кодом выйти.
struct Failure {
    message: String,
    code: i32,
}

fn open_failure(path: &Path, error: &dyn std::fmt::Display) -> Failure {
    Failure {
        message: format!(
            "Не удалось открыть базу данных.\n\nПричина: {error}\nФайл: {}\n\nПроверьте, что папка доступна для записи, и запустите «Верстак» снова.",
            path.display()
        ),
        code: 1,
    }
}

fn boot() -> Result<Boot, Failure> {
    let path = Store::default_path().map_err(|error| Failure {
        message: format!("Не удалось определить, где лежит база данных.\n\nПричина: {error}"),
        code: 1,
    })?;
    let lock = instance::acquire(&path).map_err(|error| match error {
        LockError::AlreadyRunning => Failure {
            message: ALREADY_RUNNING.into(),
            code: 0,
        },
        LockError::Io(error, lock_path) => open_failure(&lock_path, &error),
    })?;
    let fail = |error: verstak_core::Error| open_failure(&path, &error);
    let mut store = Store::open(&path).map_err(fail)?;
    onboarding::seed_if_needed(&mut store, Local::now().naive_local()).map_err(fail)?;
    // У синхронизации и наблюдателя свои соединения: окно их не ждёт.
    let worker_store = Store::open(&path).map_err(fail)?;
    let sync = SyncHandle::spawn(worker_store).map_err(|error| Failure {
        message: format!("Не удалось запустить синхронизацию: {error}"),
        code: 1,
    })?;
    Ok(Boot {
        path,
        store,
        sync: Arc::new(sync),
        _lock: lock,
    })
}

fn main() {
    let boot = match boot() {
        Ok(boot) => boot,
        Err(failure) => {
            dialog::show(&failure.message);
            std::process::exit(failure.code);
        }
    };
    let Boot {
        path,
        store,
        sync,
        _lock,
    } = boot;

    let built = tauri::Builder::default()
        .plugin(lifecycle::navigation_guard())
        .menu(lifecycle::build_menu)
        .on_menu_event(|app, event| lifecycle::on_menu_event(app, event.id().as_ref()))
        .setup(move |app| {
            watcher::spawn(app.handle().clone(), path.clone())?;
            app.manage(QuitState::default());
            app.manage(AppState::new(store, path, sync));
            Ok(())
        })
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
            external::open_external,
            mac::events,
            mac::sync_status,
            mac::set_sync_enabled,
            mac::sync_now,
        ])
        .build(tauri::generate_context!());
    match built {
        Ok(app) => app.run(|handle, event| lifecycle::on_run_event(handle, &event)),
        Err(error) => {
            dialog::show(&format!(
                "Не удалось запустить «Верстак».\n\nПричина: {error}"
            ));
            std::process::exit(1);
        }
    }
}
