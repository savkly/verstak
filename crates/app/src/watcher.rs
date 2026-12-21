//! Наблюдатель за базой: сообщает окну, что данные изменили.

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use verstak_core::Store;

/// Событие для интерфейса.
const EVENT: &str = "store-changed";

/// Запускает поток с отдельным соединением. Раз в секунду читает `data_version`; он меняется,
/// когда базу изменило другое соединение: CLI, синхронизация или команда окна.
pub(crate) fn spawn(app: AppHandle, path: PathBuf) -> std::io::Result<()> {
    thread::Builder::new()
        .name("store-watcher".into())
        .spawn(move || watch(&app, &path))
        .map(|_| ())
}

fn watch(app: &AppHandle, path: &std::path::Path) {
    let Ok(store) = Store::open(path) else {
        eprintln!("наблюдатель не смог открыть базу {}", path.display());
        return;
    };
    let mut last = store.data_version().ok();
    loop {
        thread::sleep(Duration::from_secs(1));
        // Временная ошибка чтения (например, база занята) — просто пропускаем такт.
        let Ok(version) = store.data_version() else {
            continue;
        };
        if last != Some(version) {
            last = Some(version);
            // Закрытое окно — слать некому, это не ошибка.
            let _ = app.emit(EVENT, ());
        }
    }
}
